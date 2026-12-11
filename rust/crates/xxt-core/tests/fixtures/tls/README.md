Test-only TLS files for the http.rs test `extra_roots_trust_an_intercepting_proxy`: a throwaway CA
(`ca.der`; its key was deleted) and a `localhost` certificate it signed (`leaf.der`, key `leaf.key.der`).
They stand in for the root of an HTTPS-intercepting program (a GitHub accelerator, antivirus
HTTPS scanning). Not secrets.
