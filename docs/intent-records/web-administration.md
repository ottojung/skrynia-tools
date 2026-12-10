$id-2006686696634046
title: Web-based Skrynia Tools administration and atomic release management
date: 2026/12/08
source: @ottojung
kind: requirement

The web administration interface is an ordinary static application. It
uses the same shared grant-based WASM programs and operations as all other
clients, via the public Program 0 dispatcher. The operator supplies the
root token; administrative authority does not come from the client or a
special program. The CLI installs the web admin; the web admin installs
other applications and manages grants, capabilities, quotas and usage.
It does not introduce users/accounts or unprovided operations.

The web interface must display every retained version of every app and
support atomically changing any application's active code release to
any previous or later retained version. Rollback does not perform data
migrations or copy release files.
