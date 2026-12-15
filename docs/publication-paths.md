# Publication path inventory

| Path or surface | Role |
| --- | --- |
| `operator/security/publication-root.sha256` | Private standalone publication credential verifier |
| `user/p0-programs/<id>.wasm` | Private ordinary program repository |
| `user/security/program-management.sha256` | Independent private management verifier |
| `user/grant-service/versions/` | Private immutable grant object versions |
| Operator-selected SQLite database | Private grant metadata and notification outbox |
| Operator-selected shared tmpfs | One volatile RAM object for kernel and provider; never served |
| Operator-selected publication stage | Private hard-link staging |
| `apps/<app>/...` in the public root | Explicitly published regular inodes only |

The standalone [publication root](../publication-root/README.md) uses its
own credential on a private kernel. The common grants program authorizes
publication through its usual grant interface. Both exchange data with
the trusted provider using [shared RAM](../ram-ffi/README.md), not persistent
request files or pointers into a WASM instance's private memory.

The provider's source, stage and public directories share one mount and
are disjoint. Only the public subtree is mounted in nginx. Neither the
database, ABI roots, shared RAM, nor staging is ever a static root.
Use explicit hard-link publication and unpublication. Replacing the
private name does not switch the public inode until explicit publish.
See the [provider contract](../publish-provider/README.md).
