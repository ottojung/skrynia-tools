$id-2200253190606287
title: Program 0 is a transport-agnostic program-ID execution proxy
date: 2026/12/07
source: @ottojung
kind: requirement

Applications invoke Program 0 with the ID of the desired program and its
payload. Program 0 loads the corresponding executable from disk and evaluates
it. Program IDs must be cryptographically random identifiers. Program 0
must not impose any secrecy requirement on IDs or speculate about their
secrecy. There is no separate Program 0 authentication token, authentication
scheme, or mandatory specialized trusted gateway. Program 0 must not know or
assume whether its transport is HTTPS, plain HTTP, or another transport.

Program 0 exposes only public program invocation. Program creation,
modification and deletion belong to a separate management program, not
to the public Program 0 interface. Creation must not be available to
everyone. Program IDs remain non-secret opaque identifiers; the ability
to invoke a program is distinct from the authority to manage programs.
The management authorization mechanism is not a Program 0 authentication
protocol.

Program 0 defines a common userland protocol describing where and how
programs are stored on disk and cached in shared RAM. The management
program follows this protocol using ordinary machine operations; it
does not require a privileged Program 0 operation or a special program ID.
Disk remains the persistent source of program bytes; RAM caching must not
change lifecycle semantics.

Programs installed through management are trusted software. Access to
management is restricted to trusted users who may install such software.
Programs may have unrestricted access to RAM or disk if their interfaces
and implementation require it. Each program is responsible for deciding
what operations it exposes to its callers. Program 0 need not isolate
trusted programs from each other or enforce registry-specific privileges.
The registry protocol is cooperative, not an access-control boundary.

Exact API framing, management authentication, storage layout, replacement
semantics and cache algorithms are design choices, not additional owner
intent.

Program 0 is a proxy, not an application service. Do not change the generic
kernel ABI to implement this design. Downstream designs belong here, not in
the kernel repository. The fixed-guest dispatch, global operator-token
authentication and specialized authentication gateway are withdrawn.

$id-1783907431270646
title: Keep program executables resident in shared RAM
date: 2026/12/12
source: @ottojung (voice)
kind: requirement

Skrynia Tools assumes that shared RAM is large enough to cache all program
executables together. Loading one program must not evict another, causing
repeated disk reads when callers alternate between programs. Disk remains the
durable source of truth; a RAM cache cannot change the meaning of replacing
or removing a program.
