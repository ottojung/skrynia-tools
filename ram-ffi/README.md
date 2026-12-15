# Shared RAM FFI transport

A cooperative userland protocol on the kernel's existing volatile RAM object.
The guest and trusted provider agree on named typed HTTP FFI with scalar
arguments: slot offset, generation, input length and output capacity.
The provider returns the output length as i64. The caller defines limits
and payload encoding. The transport carries no application authority.

The slot begins with one atomic state byte and eight little-endian generation
bytes, followed by input and output ranges. The arena allocator in
`skrynia-program-repository` protects its metadata with the registry lease.
The lease is never held during eval, SQL, network I/O or file publication.
The guest writes input and marks READY. The provider claims READY with CAS,
checks the generation again, and validates the entire range under a shared
resize guard before executing an effect. It writes output and marks COMPLETE.
The guest validates completion and releases the slot. Each reuse increments
the generation; an exhausted generation is retired rather than reused.

If the HTTP reply is lost, the parent's eval boundary catches the failure.
A READY slot can be released; an ACTIVE slot becomes ABANDONED and cannot
be reused until its provider finishes and marks it FREE. A delayed request
for an older generation cannot execute a newer request's payload. Neither
side automatically retries the effect. Restarting the kernel creates fresh
RAM; provider discovery pins that instance and stale attachments fail closed.
Restart the provider and kernel together.

This is a cooperative protocol among trusted installed programs and the
operator's private FFI process, not a kernel-enforced authority boundary.
The guest supplies the compiled trampoline; it reads five u64 scalars
(the last is a caller-selected operation) and writes the i64 result length.
