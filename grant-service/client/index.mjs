// Shared grant-service browser client entry. The single implementation of
// the native wire lives in client.mjs and frame.mjs; applications import
// this directory entry so there is no app-specific framing or transport.
export * from './client.mjs';
export * from './frame.mjs';
