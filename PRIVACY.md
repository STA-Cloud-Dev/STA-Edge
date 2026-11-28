# Privacy policy — STA Proxy Manager SSL

Last updated: 28 November 2026.

STA Proxy Manager SSL has no application analytics or advertising telemetry. Its configuration and activity history are stored on the device, or in the database chosen by the user for Cloud Workspace.

## Connections made by the application

- SSH connections go to the servers selected by the user. SSH credentials and commands are sent to those servers to perform the selected operation.
- Cloud Workspace connects to the MySQL, MariaDB or PostgreSQL database supplied by the user. Shared configuration and any credentials included in that workspace become accessible to users of that database. The database operator controls its security and retention. Workspace data is not given an additional shared-password encryption layer by this application.
- Update checks contact GitHub Releases for STA-Cloud-Dev/STA-Edge. GitHub can receive ordinary connection metadata, such as IP address and request user agent. Downloaded update packages are verified before the operating system installer is started.
- User-requested DNS/HTTPS health checks can contact the supplied domains, upstreams and public DNS resolvers, including Cloudflare, Google and Quad9. The destination services receive the corresponding requests.
- Certificate issuance and renewal run on the selected VPS. Certbot and Caddy contact the configured certificate authority; DNS-01 operations contact the chosen DNS provider, such as Cloudflare. Public certificates may appear in certificate-transparency logs. Provider tokens are sent to the selected VPS for that operation.
- User-requested package installation and build-tool preparation contact the relevant software repositories. Their own privacy policies and service terms apply.

The application does not operate a central STA Cloud service that receives the user's VPS configuration. Windows DPAPI and Android Keystore protect local credentials where implemented. App Lock restricts access inside the application; it does not replace operating-system or database access controls.

## Control and deletion

Users can remove saved Nodes/keys, change workspaces and delete local application data. Changes to shared Cloud Workspace data can affect other connected clients. VPS task logs, backups, Certbot files and remote database backups are managed separately on those systems; uninstalling the app does not delete them.

For questions or reports, use the project's GitHub issue tracker. Do not include passwords, private keys, database URLs containing credentials or provider tokens in a public issue.
