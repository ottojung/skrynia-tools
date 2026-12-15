#!/usr/bin/env bash
# Real provider image with a host-side owner using the actual kernel RAM library.
set -euo pipefail
cd "$(dirname "$0")/.."
IMAGE="${1:-skrynia-publish-provider:test}"
ENGINE="${CONTAINER_ENGINE:-podman}"
PORT="${SMOKE_PORT:-18787}"
NAME="skrynia-provider-smoke-$$"
ROOT="$(mktemp -d)"
RAM="$(mktemp -d /dev/shm/skrynia-pub-smoke-XXXXXX)"
OWNER_PID=
cleanup() {
  "$ENGINE" rm -f "$NAME" >/dev/null 2>&1 || true
  if [ -n "$OWNER_PID" ]; then kill "$OWNER_PID" 2>/dev/null || true; wait "$OWNER_PID" 2>/dev/null || true; fi
  rm -rf "$ROOT" "$RAM"
}
trap cleanup EXIT
mkdir -p "$ROOT/publication"/{source/apps/hello,public,stage}
printf 'hello' > "$ROOT/publication/source/apps/hello/index.html"
cargo build --locked --manifest-path publish-provider/Cargo.toml --example ram_owner
"${CARGO_TARGET_DIR:-publish-provider/target}/debug/examples/ram_owner" "$RAM" apps/hello/index.html > "$ROOT/owner.log" &
OWNER_PID=$!
for ((i=0;i<200;i++)); do
  if grep -q '^READY$' "$ROOT/owner.log"; then break; fi
  kill -0 "$OWNER_PID"
  sleep .05
done
grep -q '^READY$' "$ROOT/owner.log"
userns=()
if [ "$ENGINE" = podman ]; then userns=(--userns=keep-id); fi
"$ENGINE" run -d --name "$NAME" --network host --read-only "${userns[@]}" \
  --user "$(id -u):$(id -g)" -v "$RAM:/srv/ram:rw" \
  -v "$ROOT/publication:/srv/publication:rw" \
  -e "PUBLICATION_PROVIDER_BIND=127.0.0.1:$PORT" "$IMAGE" >/dev/null
PORT="$PORT" RAM="$RAM" ROOT="$ROOT" python3 - <<'PY'
import http.client,json,os,pathlib,struct,time
root=pathlib.Path(os.environ["ROOT"])/"publication"
ram=pathlib.Path(os.environ["RAM"])/"ram"
port=int(os.environ["PORT"])
path=b"apps/hello/index.html"
def request(method,name,body=None):
    c=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
    try:
        c.request(method,"/"+name,body=body)
        r=c.getresponse()
        return r.status,r.read()
    finally:c.close()
for _ in range(200):
    try:
        status,body=request("GET","syscalls_list")
        if status==200:
            assert json.loads(body)=={"functions":[
                {"name":name,"params":["i64"]*4,"results":["i64"]}
                for name in ["publish","unpublish"]]}
            break
    except OSError:pass
    time.sleep(.05)
else:raise AssertionError("provider not ready")
for i,name in enumerate(["publish","publish","unpublish","unpublish"]):
    base=i*8192
    body=bytes([1,4])+b"".join(bytes([0x40])+struct.pack("<Q",n) for n in (base,1,len(path),4))
    status,result=request("POST",name,body)
    assert (status,result)==(200,bytes([1,1,0x40])+struct.pack("<q",4))
    with ram.open("rb") as f:
        assert os.pread(f.fileno(),1,base)==b"\x04"
        assert os.pread(f.fileno(),4,base+9+len(path))==b"\0"*4
    src=root/"source"/path.decode()
    dst=root/"public"/path.decode()
    if name=="publish":assert not dst.is_symlink() and dst.samefile(src)
    else:assert not dst.exists()
    assert src.read_bytes()==b"hello"
    assert request("POST",name,body)[0]==500
print("PASS: container shared RAM, hard links, withdraw and replay rejection")
PY
