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

Program 0 must provide an interface specifying program creation, invocation
and deletion. Program 0 caches programs in shared RAM. Disk remains the
persistent source of program bytes; RAM caching must not change lifecycle
semantics. Exact API framing and cache algorithms are design choices, not
additional owner intent.

Program 0 is a proxy, not an application service. Do not change the generic
kernel ABI to implement this design. Downstream designs belong here, not in
the kernel repository. The fixed-guest dispatch, global operator-token
authentication and specialized authentication gateway are withdrawn.
