import assert from 'node:assert/strict';
import { test } from 'node:test';
import { decodeFrame, encodeFrame } from './frame.mjs';
import {
  buildCreate,
  buildGet,
  buildList,
  grantCreate,
  grantGet,
  grantList,
  grantRequest,
  grantCall,
  grantModify,
  parseResponse,
  sha256Hex,
} from './client.mjs';

const text = (s) => new TextEncoder().encode(s);

function successFrame(result, body = new Uint8Array(0)) {
  return encodeFrame({ v: 1, ok: true, result }, body);
}

function errorFrame(error) {
  return encodeFrame({ v: 1, ok: false, error }, new Uint8Array(0));
}

test('frame round trip preserves header and bytes', () => {
  const header = { v: 1, op: 'create', token: 't', key: 'a.b' };
  const { header: back, body } = decodeFrame(encodeFrame(header, text('payload')));
  assert.deepEqual(back, header);
  assert.deepEqual(Buffer.from(body), Buffer.from('payload'));
});

test('frame rejects truncated length, truncated header and bad JSON', () => {
  assert.throws(() => decodeFrame(new Uint8Array([1, 2, 3])), /too short/);
  assert.throws(() => decodeFrame(new Uint8Array([9, 0, 0, 0, 1, 2])), /truncated header/);
  assert.throws(() => decodeFrame(encodeFrame('nope', null)), /must be an object/);
  const bad = new Uint8Array(4 + 3);
  new DataView(bad.buffer).setUint32(0, 3, true);
  bad.set(text('}{}'), 4);
  assert.throws(() => decodeFrame(bad), /not JSON/);
});

test('frame rejects non-object headers and other versions', () => {
  assert.throws(() => encodeFrame([1], null), /must be an object/);
  assert.throws(() => decodeFrame(encodeFrame({ v: 2, ok: true, result: null }, null)), /unsupported frame version/);
});

test('request builders emit the exact protocol headers', () => {
  const get = decodeFrame(buildGet('a.b'));
  assert.deepEqual(get.header, { v: 1, op: 'get', key: 'a.b' });
  assert.equal(get.body.length, 0);
  const create = decodeFrame(buildCreate('tok', 'a.b', text('v')));
  assert.deepEqual(create.header, { v: 1, op: 'create', token: 'tok', key: 'a.b' });
  assert.deepEqual(Buffer.from(create.body), Buffer.from('v'));
  const list = decodeFrame(buildList('tok', 'a.*', { limit: 200 }));
  assert.deepEqual(list.header, { v: 1, op: 'list', token: 'tok', locations: 'a.*', limit: 200 });
  assert.throws(() => buildCreate('', 'a', text('x')), /token is required/);
});

test('parseResponse returns result plus trailing bytes, or the stable error', () => {
  const ok = parseResponse(successFrame({ bytes: 3, sha256: 'ab'.repeat(32) }, text('abc')));
  assert.equal(ok.result.bytes, 3);
  assert.deepEqual(Buffer.from(ok.body), Buffer.from('abc'));
  assert.throws(() => parseResponse(errorFrame('object_exists')), /object_exists/);
  try {
    parseResponse(errorFrame('object_exists'));
  } catch (error) {
    assert.equal(error.code, 'object_exists');
  }
  assert.throws(() => parseResponse(successFrame(undefined)), /missing result/);
  assert.throws(() => parseResponse(successFrame({ a: 1 }, text('junk')), { expectBody: false }), /trailing bytes/);
  assert.throws(() => parseResponse(encodeFrame({ v: 1 }, null)), /missing ok/);
});

test('sha256Hex matches a known digest', async () => {
  assert.equal(await sha256Hex(text('abc')), 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
});

function mockFetch(handler) {
  return async (url, options) => handler(url, options);
}

function okResponse(frame) {
  return {
    status: 200,
    body: {
      getReader() {
        let done = false;
        return {
          async read() {
            if (done) return { done: true, value: undefined };
            done = true;
            return { done: false, value: frame };
          },
          async cancel() {},
        };
      },
    },
  };
}

test('grantRequest round-trips get/create/list through a mock transport', async () => {
  const seen = [];
  const fetchImpl = mockFetch(async (url, options) => {
    seen.push(options.body);
    const prefix = options.body.subarray(0, 32);
    assert.equal(prefix.length, 32);
    const { header } = decodeFrame(options.body.subarray(32));
    if (header.op === 'get') return okResponse(successFrame({ bytes: 1, sha256: await sha256Hex(text('x')) }, text('x')));
    if (header.op === 'create') return okResponse(successFrame({ bytes: 2, sha256: await sha256Hex(text('yz')) }));
    return okResponse(successFrame({ keys: ['a.b'], next: null }));
  });
  const base = { endpoint: 'https://x/_skrynia/', programIdHex: '33'.repeat(32), fetchImpl };
  const got = await grantGet({ ...base, key: 'a.b' });
  assert.deepEqual(Buffer.from(got.body), Buffer.from('x'));
  const made = await grantCreate({ ...base, token: 'tok', key: 'a.c', value: text('yz') });
  assert.equal(made.result.bytes, 2);
  const listed = await grantList({ ...base, token: 'tok', locations: 'a.*', limit: 200 });
  assert.deepEqual(listed.result.keys, ['a.b']);
  assert.equal(seen.length, 3);
  for (const sent of seen) {
    assert.equal(sent.length, 32 + decodeFrame(sent.subarray(32)).body.length + 4 + JSON.stringify(decodeFrame(sent.subarray(32)).header).length);
  }
});


test('grantCall forwards caller abort signal and timeout', async () => {
  const ac = new AbortController();
  const fetchImpl = mockFetch((_url, options) => new Promise((_resolve, reject) => {
    options.signal.addEventListener('abort', () => reject(new DOMException('aborted', 'AbortError')), { once: true });
  }));
  const p = grantCall({ endpoint:'https://x/', programIdHex:'33'.repeat(32), fetchImpl, signal: ac.signal, timeoutMs: 1000 }, { op:'get', key:'a' });
  ac.abort();
  await assert.rejects(p, e => e && e.name === 'AbortError');

  const timeoutFetch = mockFetch((_url, options) => new Promise((_resolve, reject) => {
    options.signal.addEventListener('abort', () => reject(options.signal.reason || new DOMException('aborted', 'AbortError')), { once: true });
  }));
  await assert.rejects(
    () => grantCall({ endpoint:'https://x/', programIdHex:'33'.repeat(32), fetchImpl: timeoutFetch, timeoutMs: 1 }, { op:'get', key:'a' }),
    e => e && (e.name === 'AbortError' || e.name === 'TimeoutError'),
  );
});

test('grantRequest surfaces definitive errors and marks transport failures unknown', async () => {
  const programIdHex = '33'.repeat(32);
  const failing = mockFetch(async () => okResponse(errorFrame('object_exists')));
  try {
    await grantCreate({ endpoint: 'https://x/', programIdHex, token: 't', key: 'k', value: text('v'), fetchImpl: failing });
    assert.fail('must throw');
  } catch (error) {
    assert.equal(error.code, 'object_exists');
    assert.equal(error.transport, undefined);
  }
  const down = mockFetch(async () => ({ status: 500 }));
  try {
    await grantGet({ endpoint: 'https://x/', programIdHex, key: 'k', fetchImpl: down });
    assert.fail('must throw');
  } catch (error) {
    assert.equal(error.transport, true);
  }
  const badFrame = mockFetch(async () => okResponse(new Uint8Array([1, 2])));
  try {
    await grantGet({ endpoint: 'https://x/', programIdHex, key: 'k', fetchImpl: badFrame });
    assert.fail('must throw');
  } catch (error) {
    assert.equal(error.transport, true);
  }
});

test('strict errors and bodyless acknowledgements cannot masquerade as a definitive outcome', async () => {
  const base={endpoint:'https://x/',programIdHex:'33'.repeat(32)};
  for(const header of [
      {v:1,ok:false}, {v:1,ok:false,error:'bad',result:null},
      {v:1,ok:'true',result:null}, {v:1,ok:true},
  ]) {
    const fetchImpl=mockFetch(async()=>okResponse(encodeFrame(header,null)));
    await assert.rejects(grantCall({...base,fetchImpl},{op:'delete',token:'t',key:'x'}), e=>e.transport===true);
  }
  for(const response of [
      encodeFrame({v:1,ok:false,error:'object_exists'},text('junk')),
      successFrame(null,text('junk')),
      successFrame({bytes:1,sha256:'00'.repeat(32)}),
  ]) {
    const fetchImpl=mockFetch(async()=>okResponse(response));
    await assert.rejects(grantModify({...base,fetchImpl,token:'t',key:'x',value:text('v')}), e=>e.transport===true);
  }
});

test('response bound and rejected fetch are unknown transport outcomes', async () => {
  const base={endpoint:'https://x/',programIdHex:'33'.repeat(32)};

  // A rejected fetch is wrapped, never surfaced as a raw TypeError.
  await assert.rejects(
    () => grantRequest({...base,frame:buildGet('a'),fetchImpl:mockFetch(async()=>{throw new TypeError('offline');})}),
    e=>e.transport===true&&/unreachable/.test(e.message),
  );

  // Any non-200 status is unavailable, not a definitive grant answer.
  for(const status of [404,503]){
    await assert.rejects(
      ()=>grantRequest({...base,frame:buildGet('a'),fetchImpl:mockFetch(async()=>({status,body:null}))}),
      e=>e.transport===true,
    );
  }

  // Responses above the caller bound are rejected and the stream is cancelled.
  let cancelled=false;
  const chunk=new Uint8Array(4096);
  const oversized={status:200,body:{getReader(){let sent=false;return{
    async read(){if(sent)return{done:true,value:undefined};sent=true;return{done:false,value:chunk};},
    async cancel(){cancelled=true;},
  };}}};
  await assert.rejects(
    ()=>grantRequest({...base,frame:buildGet('a'),maxResponseBytes:64,fetchImpl:mockFetch(async()=>oversized)}),
    e=>e.transport===true&&/exceeds limit/.test(e.message),
  );
  assert.equal(cancelled,true);
});

test('all subscription and grant calls share one envelope', async () => {
  const seen=[];
  const fetchImpl=mockFetch(async (_,options)=>{
    seen.push(decodeFrame(options.body.subarray(32)).header);
    return okResponse(successFrame(null));
  });
  const base={endpoint:'https://x/',programIdHex:'33'.repeat(32),fetchImpl};
  const ops=['head','delete','delegate','inspect','issueToken','revokeToken','revokeGrant',
    'vapid','subscribe','updateSubscription','unsubscribe'];
  for(const op of ops) await grantCall(base,{op});
  assert.deepEqual(seen,ops.map(op=>({op,v:1})));
});

test('native timeout reason remains distinguishable and is an unknown outcome', async () => {
  const fetchImpl=(_url,opts)=>new Promise((_ok, reject)=>{
    if(opts.signal.aborted) reject(opts.signal.reason);
    else opts.signal.addEventListener('abort',()=>reject(opts.signal.reason),{once:true});
  });
  const base={endpoint:'https://x/',programIdHex:'33'.repeat(32),fetchImpl};
  await assert.rejects(grantCall({...base,timeoutMs:1},{op:'delete',key:'x',token:'t'}),
    e=>e.name==='TimeoutError'&&e.transport===true);
  const ac=new AbortController();
  const call=grantCall({...base,signal:ac.signal},{op:'delete',key:'x',token:'t'});
  ac.abort();
  await assert.rejects(call,e=>e.name==='AbortError'&&e.transport===true);
});

test('only a definitive busy frame permits repeating an unchanged request', async () => {
  const seen=[];
  const cfg={endpoint:'https://fixture.invalid/',programIdHex:'33'.repeat(32),
    fetchImpl:async(_url,opts)=>{
      seen.push(Buffer.from(opts.body));
      const reply=seen.length===1?{v:1,ok:false,error:'busy'}:{v:1,ok:true,result:null};
      return new Response(encodeFrame(reply,null));
    }};
  await grantCall(cfg,{op:'delete',token:'x',key:'a'});
  assert.equal(seen.length,2);
  assert.deepEqual(seen[0],seen[1]);
  let calls=0;
  await assert.rejects(grantCall({...cfg,fetchImpl:async()=>{
    calls++;const e=new Error('unknown outcome');e.code='busy';throw e;
  }},{op:'delete',token:'x',key:'a'}),e=>e.transport===true&&e.code===undefined);
  assert.equal(calls,1);
});

// The guest holds one request lease for the whole durable operation, so a
// competing writer can keep answering "busy" for seconds while it syncs a
// large object under I/O latency. Busy is a definitive non-execution, so the
// client must keep retrying with a growing, capped, bounded backoff instead
// of failing after a few hundred milliseconds. Timers are stubbed so the
// adversarial window is simulated exactly and the test stays instant.
async function withRecordedTimers(run) {
  const realSetTimeout = globalThis.setTimeout;
  const delays = [];
  globalThis.setTimeout = (fn, ms) => { delays.push(ms); return realSetTimeout(fn, 0); };
  // The per-request timeout timer (15s by default) is not backoff; the busy
  // backoff is capped far below it.
  const backoff = () => delays.filter((ms) => ms <= 1000);
  try { return await run(backoff); } finally { globalThis.setTimeout = realSetTimeout; }
}

test('a concurrent writer survives a long I/O lease window under bounded backoff', async () => {
  const value = text('concurrent value');
  const ack = { bytes: value.length, sha256: await sha256Hex(value) };
  const leaseHeldMs = 5000;
  await withRecordedTimers(async (backoff) => {
    let calls = 0;
    const fetchImpl = mockFetch(async () => {
      calls++;
      const virtualWaited = backoff().reduce((sum, ms) => sum + ms, 0);
      if (virtualWaited < leaseHeldMs) return okResponse(errorFrame('busy'));
      return okResponse(successFrame(ack));
    });
    const result = await grantModify({
      endpoint: 'https://fixture.invalid/', programIdHex: '33'.repeat(32),
      fetchImpl, token: 'tok', key: 'k', value,
    });
    assert.deepEqual(result.result, ack);
    assert.ok(calls > 8, `busy retries must outlast the old 8-attempt bound, saw ${calls}`);
  });
});

test('persistent busy still exhausts a bounded retry budget instead of hanging', async () => {
  await withRecordedTimers(async (backoff) => {
    let calls = 0;
    const fetchImpl = mockFetch(async () => { calls++; return okResponse(errorFrame('busy')); });
    await assert.rejects(
      grantModify({ endpoint: 'https://fixture.invalid/', programIdHex: '33'.repeat(32),
        fetchImpl, token: 'tok', key: 'k', value: text('v') }),
      (error) => error.code === 'busy' && error.transport === undefined,
    );
    const delays = backoff();
    const total = delays.reduce((sum, ms) => sum + ms, 0);
    assert.ok(total <= 60_000, `backoff must stay bounded, waited ${total}ms`);
    assert.ok(delays.every((ms, i) => i === 0 || ms >= delays[i - 1]), 'backoff never shrinks');
    assert.ok(delays[delays.length - 1] <= 1000, 'backoff is capped');
    assert.equal(calls, delays.length + 1, 'one request per attempt, no hidden replays');
  });
});

test('an abort during busy backoff stops retrying immediately', async () => {
  await withRecordedTimers(async () => {
    const ac = new AbortController();
    let calls = 0;
    const fetchImpl = mockFetch(async () => {
      calls++;
      ac.abort();
      return okResponse(errorFrame('busy'));
    });
    await assert.rejects(
      grantModify({ endpoint: 'https://fixture.invalid/', programIdHex: '33'.repeat(32),
        fetchImpl, token: 'tok', key: 'k', value: text('v'), signal: ac.signal }),
      (error) => error.code === 'busy',
    );
    assert.equal(calls, 1, 'no retry after the caller aborted');
  });
});

test('non-200 responses cancel the body stream', async () => {
  const base = { endpoint: 'https://x/', programIdHex: '33'.repeat(32) };
  let cancelled = false;
  const withBody = { status: 503, body: { async cancel() { cancelled = true; } } };
  await assert.rejects(
    () => grantRequest({ ...base, frame: buildGet('a'), fetchImpl: mockFetch(async () => withBody) }),
    (e) => e.transport === true && /unavailable/.test(e.message),
  );
  assert.equal(cancelled, true);
});

test('buffered common client can read an ordinary object above the retired 16 MiB bound', async () => {
  const body = new Uint8Array(17 * 1024 * 1024 + 3).fill(81);
  const meta = {bytes:body.length,sha256:await sha256Hex(body)};
  const result = await grantGet({endpoint:'https://fixture.invalid/',programIdHex:'ab'.repeat(32),
    key:'large',fetchImpl:async()=>new Response(successFrame(meta,body))});
  assert.deepEqual(result.result,meta);
  assert.equal(result.body.length,body.length);
  assert.equal(await sha256Hex(result.body),meta.sha256);
});
