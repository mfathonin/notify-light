# ADR 0004: Cloud-first releases

Accepted direction: public GitHub repository; standard hosted runners, AMD64 first, manual release workflow, compressed agent and checksums in Releases, GHCR for the server. Minimize CI workload and temporary artifact retention; defer formal tests to v0.3, retain minimal smoke checks and manual validation. No scheduled nightly builds initially. Supply a version-aware standalone installer; no automatic production updates. Verify artifact integrity and publisher authenticity through a documented trust mechanism before stable distribution. Apache-2.0.
