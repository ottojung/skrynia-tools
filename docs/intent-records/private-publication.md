$id-8924160743518265
title: Private ABI storage and explicit constant-time publication
date: 2026/12/12
source: @ottojung (voice confirmation)
kind: requirement

All files created through the Skrynia ABI are private storage. The operator
must not expose that storage tree through nginx or another static server.
A write, replace or delete does not itself publish anything.

The shared grant service publishes selected files only by an explicit
configured FFI call. Publication of a file takes constant work in its byte
size: do not read, hash or copy the file as part of publication. Grant
authority and exact location scoping apply to explicit publication and
withdrawal too. Regular grant operations do not convey publication authority.

The current design uses explicit hard links into a separate public tree and
requires compatible filesystem placement. A private replacement creates a
fresh inode and does not change a previously published version. Serve only
the publication tree and refuse unsupported layouts instead of falling back
to byte copies. The shared grant read protocol is distinct from static
publication; the kernel remains generic. See the
[grant protocol](../../grant-service/protocol.md#explicit-publication).
