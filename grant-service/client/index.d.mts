export * from './client.mjs';
export function encodeFrame(
  header: Record<string, unknown>,
  body?: Uint8Array | string | null,
): Uint8Array;
export function decodeFrame(bytes: Uint8Array): {
  header: Record<string, unknown> & { v: number };
  body: Uint8Array;
};
