export const PROTOCOL_VERSION: number;
export interface GrantConfig {
  endpoint: string;
  programIdHex: string;
  timeoutMs?: number;
  maxResponseBytes?: number;
  fetchImpl?: typeof fetch;
  signal?: AbortSignal;
}
export type GrantOperation = 'get' | 'head' | 'create' | 'modify' | 'delete' |
  'publish' | 'unpublish' | 'list' | 'delegate' | 'inspect' | 'issueToken' | 'revokeToken' |
  'revokeGrant' | 'vapid' | 'subscribe' | 'updateSubscription' | 'unsubscribe';
export type GrantHeader = { op: GrantOperation; v?: 1 } & Record<string, unknown>;
export type GrantBody = Uint8Array | string | null;
export interface GrantReply<T = unknown> { result: T; body: Uint8Array }
export interface ObjectMetadata { bytes: number; sha256: string }
export interface ListPage { keys: string[]; next?: string | null }
export function grantCall<T = unknown>(config: GrantConfig, header: GrantHeader, body?: GrantBody): Promise<GrantReply<T>>;
export function grantGet(config: GrantConfig & {key:string; signal?: AbortSignal}): Promise<GrantReply<ObjectMetadata>>;
export function grantHead(config: GrantConfig & {key:string}): Promise<GrantReply<ObjectMetadata>>;
export function grantCreate(config: GrantConfig & {token:string;key:string;value:GrantBody}): Promise<GrantReply<ObjectMetadata>>;
export function grantModify(config: GrantConfig & {token:string;key:string;value:GrantBody;ifSha256?:string}): Promise<GrantReply<ObjectMetadata>>;
export function grantDelete(config: GrantConfig & {token:string;key:string;ifSha256?:string}): Promise<GrantReply<null>>;
export function grantPublish(config: GrantConfig & {token:string;key:string;ifSha256:string}): Promise<GrantReply<null>>;
export function grantUnpublish(config: GrantConfig & {token:string;key:string}): Promise<GrantReply<null>>;
export function grantList(config: GrantConfig & {token:string;locations:string;limit?:number;after?:string}): Promise<GrantReply<ListPage>>;
export function sha256Hex(bytes:Uint8Array):Promise<string>;
export function buildGet(key:string):Uint8Array;
export function buildCreate(token:string,key:string,value:GrantBody):Uint8Array;
export function buildList(token:string,locations:string,options?:{limit?:number;after?:string}):Uint8Array;
export function grantRequest<T=unknown>(config:GrantConfig & {frame:Uint8Array;expectBody?:boolean}):Promise<GrantReply<T>>;
export function parseResponse<T=unknown>(bytes:Uint8Array,options?:{expectBody?:boolean}):GrantReply<T>;
