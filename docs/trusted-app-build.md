# Build an application from GitHub

Run the local `skrynia-build-app` executable from a trusted operator build environment, separate from the grant-service host and its credentials:

```
skrynia-build-app https://github.com/OWNER/REPO FULL_40_HEX_COMMIT source/APP /path/to/absent-work-directory
```

The command creates a private new checkout, fetches the exact commit, verifies HEAD, and invokes `make build` in the chosen subdirectory while retaining the full monorepo. It requires a fresh `build/` directory with `index.html` and rejects symlinks or nonregular entries in that directory. On success it prints the absolute path to the build output. Failed checkouts/builds remain for inspection; choose a new work directory to retry.

The command executes repository-provided build code with the operator's local permissions. It is **not** a security sandbox. Only run it for code you trust, with an isolated unprivileged account/container and no grant tokens, production mounts, or unrelated secrets available. No deployment or server mutation happens during this step.

Use the ordinary grant web administration interface to upload the resulting build directory to a versioned application release, using the selected full commit as its release ID. Do not place deployment credentials in the build directory. Activation and rollback use the separate active-pointer operation; the build step does not activate anything.

The builder is the separate `skrynia-build-app` binary. The deployment CLI remains `skrynia-grant-cli OP`; there is no build operation on it and no default operation that could be confused with a build.

Along also requires a service worker, web manifest and icon at the stable app-origin root. Install those three explicitly as stable root assets (`sw.js`, `manifest.webmanifest`, `icon.svg`) with the ordinary direct installer — before or independently of a versioned release — and keep them stable across releases. This documents the required explicit installation only; it does not claim full PWA activation or installability proof.
