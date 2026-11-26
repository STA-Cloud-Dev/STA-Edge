# PROJECT: STA PROXY MANAGER

## 1. Mục tiêu dự án

Xây dựng ứng dụng STA Proxy Manager chuyên quản lý Caddy Reverse Proxy, Domain, SSL Certificate và Certbot trên nhiều VPS Linux thông qua giao thức SSH.

Ứng dụng hoạt động độc lập, không yêu cầu cài đặt agent thường trực trên VPS, không yêu cầu mở thêm port quản lý ngoài SSH và không phụ thuộc vào máy chủ trung gian.

Hỗ trợ đầy đủ hai nền tảng:

- Windows: EXE, Setup EXE.
- Android: APK, hỗ trợ điện thoại và tablet.
- Sử dụng chung mã nguồn và logic nghiệp vụ.
- Giao diện hiện đại, hiệu năng cao, dung lượng nhẹ.
- Toàn bộ chức năng phải hoạt động thực tế, không sử dụng dữ liệu giả.

## 2. Công nghệ bắt buộc

- Core Backend: Rust.
- Desktop & Mobile Framework: Tauri 2.
- Async Runtime: Tokio.
- SSH Client: Russh hoặc thư viện SSH Rust tương thích Windows và Android.
- Frontend: React + TypeScript.
- UI: Tailwind CSS + shadcn/ui.
- Icons: Lucide Icons.
- Database: SQLite.
- Serialization: Serde.
- Logging: Tracing.
- HTTP Client: Reqwest với Rustls.
- Quản lý lỗi: Thiserror, Anyhow.
- Bảo mật thông tin đăng nhập: Windows Credential Manager, Android Keystore hoặc giải pháp mã hóa an toàn tương đương.

Toàn bộ logic SSH, xử lý Caddyfile, Certbot, quản lý hệ thống, bảo mật, kiểm tra và thực thi lệnh phải được triển khai bằng Rust.

Frontend chỉ đảm nhiệm hiển thị giao diện và giao tiếp với Rust Backend.

Ưu tiên thư viện Rust thuần, hạn chế phụ thuộc native không cần thiết để đảm bảo khả năng cross-platform.

## 3. Dashboard

Thiết kế Dashboard tổng quan hiển thị:

- Tổng số Node.
- Node Online.
- Node Offline.
- Node đang kết nối.
- Tổng số Domain.
- Tổng số Reverse Proxy.
- Tổng số SSL Certificate.
- SSL còn hiệu lực.
- SSL sắp hết hạn.
- SSL đã hết hạn.
- Domain hoạt động bình thường.
- Domain gặp lỗi.
- Trạng thái Caddy.
- Trạng thái Certbot.
- CPU Usage.
- RAM Usage.
- Disk Usage.
- Network Usage.
- Server Uptime.
- Hoạt động gần đây.
- Thông báo lỗi.
- Cảnh báo chứng chỉ SSL.

Hỗ trợ Refresh từng Node và Refresh All Nodes.

Không liên tục gửi quá nhiều lệnh SSH gây tăng tải VPS.

## 4. Node Manager — Quản lý VPS

Tạo mục Node Manager riêng biệt.

Hỗ trợ:

- Add Node.
- Edit Node.
- Delete Node.
- Duplicate Node.
- Connect Node.
- Disconnect Node.
- Reconnect Node.
- Test Connection.
- Refresh Node.
- Enable/Disable Node.
- Search Node.
- Filter Node.
- Group Nodes.
- Import/Export Node.

Thông tin khi Add Node:

- Node Name.
- Hostname hoặc IP Address.
- SSH Port, mặc định 22.
- SSH Username.
- Authentication Method.
- SSH Password.
- SSH Private Key.
- SSH Key Passphrase.
- Sudo Password nếu cần.
- Connection Timeout.
- Keep Alive Interval.
- Caddyfile Path.
- Caddy Service Name.
- Node Description.
- Tags.

Hỗ trợ các phương thức xác thực:

- SSH Password.
- SSH Private Key.
- SSH Private Key có Passphrase.
- SSH Keyboard Interactive nếu máy chủ hỗ trợ.
- SSH Key và sudo password riêng biệt.

Cho phép lựa chọn SSH Key từ Key Manager.

Sau khi kết nối thành công, tự động kiểm tra:

- Operating System.
- Linux Distribution.
- Kernel Version.
- CPU Architecture.
- Hostname.
- Public IP nếu xác định được.
- Private IP.
- CPU Model.
- CPU Cores.
- RAM.
- Disk.
- Uptime.
- Quyền root hoặc sudo.
- Systemd Availability.
- Caddy Installation.
- Caddy Version.
- Certbot Installation.
- Certbot Version.
- Caddyfile Location.
- Các port đang lắng nghe.
- Trạng thái firewall nếu có quyền truy cập.

Hỗ trợ ít nhất Debian, Ubuntu và các bản phân phối Linux sử dụng systemd.

Tuyệt đối không tự động thay đổi cấu hình hệ thống khi chỉ thực hiện Test Connection.

Xóa Node khỏi ứng dụng không được xóa dữ liệu hoặc cấu hình trên VPS.

## 5. SSH Key Manager

Tạo mục SSH Keys riêng biệt, không gộp chung vào Node Manager.

Chức năng:

- Add SSH Key.
- Import SSH Private Key từ file.
- Import SSH Key bằng cách dán nội dung.
- Edit Key Name.
- Delete Key.
- Generate SSH Key.
- View Public Key.
- Copy Public Key.
- Export Public Key.
- Export Private Key có xác nhận bảo mật.
- Check Key Format.
- Validate Private Key.
- Check Passphrase.
- Display Key Fingerprint.
- Test Key Authentication.
- Assign Key to Node.
- Unassign Key from Node.
- Search và Filter Keys.

Hỗ trợ định dạng và thuật toán nếu thư viện tương thích:

- OpenSSH.
- PEM.
- RSA.
- ED25519.
- ECDSA.
- Private Key có hoặc không có Passphrase.
- PPK nếu có thể triển khai an toàn.

Cho phép một SSH Key sử dụng cho nhiều Node.

Khi xóa Key đang được Node sử dụng, phải hiển thị danh sách Node liên quan và yêu cầu xác nhận hoặc thay thế Key trước.

Không tự động xóa public key trong authorized_keys trên VPS khi xóa Key khỏi ứng dụng.

Trên Windows hỗ trợ chọn file SSH Key bằng File Explorer.

Trên Android hỗ trợ chọn file bằng Android Storage Access Framework hoặc cơ chế File Picker tương thích.

Không yêu cầu quyền truy cập toàn bộ bộ nhớ Android nếu không cần thiết.

Không lưu Private Key, Password hoặc Passphrase dưới dạng plaintext.

Không hiển thị toàn bộ Private Key mặc định.

## 6. Caddy Manager

Sau khi kết nối Node, tự động phát hiện Caddy và cấu hình đang được dịch vụ sử dụng.

Đường dẫn mặc định:

`/etc/caddy/Caddyfile`

Cho phép thay đổi đường dẫn cho Node có cấu hình đặc biệt.

Chức năng:

- Detect Caddy.
- Check Caddy Version.
- Install Caddy.
- Update Caddy.
- Check Caddy Status.
- Start Caddy.
- Stop Caddy.
- Restart Caddy.
- Reload Caddy.
- Enable Caddy.
- Disable Caddy.
- Check Auto Start.
- Validate Caddy Configuration.
- Format Caddyfile.
- View Caddy Logs.
- Export Caddyfile.
- Import Caddyfile.
- Backup Configuration.
- Restore Configuration.

Việc cài đặt và cập nhật Caddy phải có xác nhận, sử dụng nguồn cài đặt đáng tin cậy và phù hợp với hệ điều hành.

Hỗ trợ các lệnh:

`systemctl status caddy`

`systemctl start caddy`

`systemctl stop caddy`

`systemctl restart caddy`

`systemctl reload caddy`

`systemctl enable caddy`

`systemctl disable caddy`

`systemctl is-active caddy`

`systemctl is-enabled caddy`

`caddy version`

`caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile`

`journalctl -u caddy`

Ưu tiên Reload thay vì Restart khi thay đổi cấu hình.

Nếu Reload thất bại, không được tự động Restart một cấu hình chưa được xác thực.

## 7. Caddyfile Parser & Configuration Manager

Xây dựng bộ xử lý Caddyfile bằng Rust.

Có khả năng đọc và nhận diện:

- Site Blocks.
- Domain.
- Subdomain.
- Multiple Domains.
- Wildcard Domains.
- Reverse Proxy.
- Upstream.
- IP Address.
- Backend Port.
- HTTP/HTTPS.
- TLS Configuration.
- Redirect.
- Header.
- Handle.
- Handle Path.
- Matchers.
- Route.
- File Server.
- Basic Authentication.
- Compression.
- Logging.
- Global Options.
- Snippets.
- Environment Variables.
- Import Directives.

Hỗ trợ đọc các file được import từ Caddyfile chính.

Ví dụ:

`import sites/*.caddy`

Không sử dụng Regex đơn giản làm phương thức duy nhất để chỉnh sửa Caddyfile.

Phải có khả năng xử lý block lồng nhau, comment, quoted string và nhiều directive phức tạp.

Có thể kết hợp bộ phân tích cú pháp Rust với lệnh caddy adapt để kiểm tra và trích xuất cấu hình hiệu lực.

Các cấu hình không được parser hỗ trợ phải được giữ nguyên.

Nếu không thể chỉnh sửa an toàn một block phức tạp, chuyển sang chế độ Advanced Editor.

Không được làm mất comment, directive, global options hoặc cấu hình của người dùng.

Hỗ trợ hai chế độ:

- Existing Caddyfile Management: quản lý cấu hình hiện có.
- Modular Configuration Management: quản lý bằng nhiều file riêng biệt.

Cấu trúc modular đề xuất:

    /etc/caddy/
    ├── Caddyfile
    ├── sites/
    │   ├── portal.caddy
    │   ├── api.caddy
    │   └── panel.caddy
    └── backups/

Không tự ý chuyển đổi cấu trúc Caddyfile hiện tại sang modular nếu người dùng chưa cho phép.

## 8. Domain & Reverse Proxy Manager

Tạo mục Domain Manager riêng.

Tự động đọc và hiển thị danh sách Domain từ Caddyfile của Node đã chọn.

Chức năng bắt buộc:

- Add Domain.
- Edit Domain.
- Delete Domain.
- Duplicate Domain.
- Enable Domain.
- Disable Domain.
- Rename Domain.
- Change Backend IP.
- Change Backend Port.
- Change SSL Mode.
- Check Domain.
- Check DNS.
- Check HTTPS.
- Check HTTP.
- Check SSL.
- Check Backend.
- Check Reverse Proxy.
- Open Website.
- Copy Domain.
- Copy Backend Address.
- Search Domain.
- Filter Domain.
- Sort Domain.
- Bulk Actions.
- Import/Export Domains.

Thông tin mỗi Domain:

- Domain Name.
- Node Name.
- Protocol.
- Upstream IP.
- Upstream Port.
- SSL Provider.
- SSL Status.
- HTTP Status Code.
- Response Time.
- DNS Status.
- Backend Status.
- Certificate Expiration.
- Configuration File.
- Last Checked.
- Last Modified.

Form Add Domain:

- Domain/Subdomain.
- Backend Protocol: HTTP hoặc HTTPS.
- Backend IP, mặc định 127.0.0.1.
- Backend Port.
- SSL Mode.
- Enable Redirect HTTP to HTTPS.
- Enable Compression.
- Enable Access Logs.
- Custom Headers.
- Custom Caddy Directives.
- Multiple Upstreams.
- Load Balancing nếu cần.

Ví dụ người dùng nhập:

Domain: portal.example.com

Backend IP: 127.0.0.1

Backend Port: 3000

Ứng dụng tạo cấu hình:

    portal.example.com {
        reverse_proxy 127.0.0.1:3000
    }

Hỗ trợ WebSocket thông qua khả năng Reverse Proxy của Caddy.

Hỗ trợ nhiều backend IP và Port cho một Domain.

Hỗ trợ Reverse Proxy tới một VPS khác.

Kiểm tra dữ liệu đầu vào, Domain hợp lệ, IP hợp lệ, Port từ 1 đến 65535.

Không cho phép trùng Site Address gây xung đột cấu hình.

Cảnh báo khi nhiều Domain sử dụng chung Backend Port nhưng không mặc định coi đó là lỗi.

## 9. Quy trình Add/Edit/Delete Domain an toàn

Khi thực hiện thay đổi Domain, phải tuân theo quy trình:

1. Kiểm tra kết nối SSH.
2. Kiểm tra quyền truy cập.
3. Đọc cấu hình mới nhất trên VPS.
4. Kiểm tra Domain và xung đột cấu hình.
5. Kiểm tra Backend IP và Port.
6. Kiểm tra DNS.
7. Tạo bản Backup.
8. Tạo cấu hình dự kiến.
9. Hiển thị Config Diff.
10. Validate toàn bộ cấu hình cùng các file import.
11. Ghi cấu hình mới theo phương thức atomic nếu phù hợp.
12. Reload Caddy.
13. Kiểm tra trạng thái Caddy.
14. Kiểm tra Domain, HTTP, HTTPS và Backend.
15. Hiển thị kết quả chi tiết.

Nếu cấu hình không hợp lệ:

- Không áp dụng cấu hình.
- Không Restart Caddy.
- Hiển thị lỗi cụ thể.
- Giữ nguyên cấu hình cũ.

Nếu Reload thất bại:

- Rollback cấu hình.
- Kiểm tra cấu hình đã khôi phục.
- Reload lại cấu hình cũ nếu cần.
- Kiểm tra trạng thái dịch vụ.
- Ghi Activity Log.

Sử dụng checksum hoặc cơ chế optimistic locking để phát hiện cấu hình bị chỉnh sửa bởi ứng dụng khác trong quá trình thao tác.

Không để hai tác vụ thay đổi Caddyfile trên cùng một Node chạy đồng thời.

Khi Delete Domain chỉ xóa block hoặc file cấu hình tương ứng.

Không tự động xóa SSL Certificate, backend service hoặc DNS record khi xóa Domain.

## 10. SSL Certificate Manager

Tạo mục SSL Certificates riêng.

Hỗ trợ bốn chế độ SSL:

- Caddy Automatic HTTPS.
- Certbot Let's Encrypt.
- Custom SSL Certificate.
- HTTP Only.

Tự động phân biệt chứng chỉ được Caddy quản lý và chứng chỉ được Certbot quản lý.

Thông tin Certificate:

- Certificate Name.
- Domain.
- SAN Domains.
- Issuer.
- Serial Number.
- Fingerprint.
- Certificate Type.
- Signature Algorithm.
- Valid From.
- Expiration Date.
- Remaining Days.
- Certificate Chain.
- Certificate Path.
- Private Key Path.
- SSL Provider.
- Auto Renewal Status.
- Certificate Status.

Chức năng:

- Add Certificate.
- Issue Certificate.
- Import Certificate.
- Edit Certificate Mapping.
- Delete Certificate.
- Renew Certificate.
- Renew All Certificates.
- Force Renew Certificate.
- Check Certificate.
- Check Certificate Chain.
- Check Certificate Expiration.
- Check Private Key Match.
- Check Certificate Permissions.
- Check TLS Connection.
- Check Supported TLS Versions.
- View Certificate Details.
- Export Public Certificate.
- Refresh Certificates.

Không hiển thị hoặc xuất SSL Private Key nếu người dùng chưa thực hiện xác nhận bảo mật.

Cảnh báo SSL theo các mốc:

- Còn dưới 30 ngày.
- Còn dưới 14 ngày.
- Còn dưới 7 ngày.
- Còn dưới 3 ngày.
- Đã hết hạn.

Cho phép người dùng tùy chỉnh ngưỡng cảnh báo.

## 11. Certbot Manager

Tạo mục Certbot Manager riêng biệt.

Chức năng bắt buộc:

- Detect Certbot.
- Install Certbot.
- Update Certbot.
- Check Certbot Version.
- List Certificates.
- Issue Certificate.
- Add Certificate.
- Edit Certificate Domains.
- Expand Certificate.
- Renew Single Certificate.
- Renew All Certificates.
- Force Renew.
- Delete Certificate.
- Revoke Certificate.
- Dry Run.
- Check Renewal Configuration.
- Check Certificate Status.
- Check Expiration.
- Check DNS.
- Check HTTP Challenge.
- Check DNS Challenge.
- Check Port 80.
- Check Port 443.
- View Renewal Logs.
- Auto Renewal Manager.
- Renewal History.

Hỗ trợ các phương thức ACME Challenge:

- HTTP-01 Standalone.
- HTTP-01 Webroot.
- DNS-01.
- Wildcard Certificate qua DNS-01.

Cho phép lựa chọn DNS Provider nếu có plugin Certbot tương thích.

Ưu tiên hỗ trợ Cloudflare DNS API cho DNS-01.

Không lưu API Token dưới dạng plaintext.

Các lệnh Certbot cơ bản:

`certbot --version`

`certbot certificates`

`certbot renew`

`certbot renew --cert-name CERT_NAME`

`certbot renew --dry-run`

`certbot renew --force-renewal`

`certbot delete --cert-name CERT_NAME`

Phải phân biệt kết quả:

- Renew thành công.
- Không có Certificate cần Renew.
- Renew thất bại.
- Renew thành công một phần.
- Certificate không tồn tại.
- DNS không hợp lệ.
- Port bị chiếm dụng.
- ACME Challenge thất bại.
- Rate Limit.
- Permission Denied.

Không chỉ dựa vào exit code để kết luận Certificate đã được gia hạn.

Phải đối chiếu thông tin Certificate trước và sau khi Renew.

## 12. Tự động Stop Caddy, Renew Certbot và Start Caddy

Đây là tính năng trọng tâm.

Khi người dùng bấm Renew Certificate hoặc Renew All Certificates, ứng dụng phải hỗ trợ chế độ tự động:

1. Kiểm tra trạng thái ban đầu của Caddy.
2. Kiểm tra Certbot.
3. Kiểm tra Certificate cần gia hạn.
4. Kiểm tra phương thức ACME Challenge.
5. Kiểm tra port đang được sử dụng.
6. Stop Caddy nếu phương thức Renew yêu cầu giải phóng port.
7. Kiểm tra Caddy đã dừng.
8. Thực hiện Certbot Renew.
9. Thu thập stdout, stderr và exit code.
10. Kiểm tra Certificate sau khi Renew.
11. Khởi động lại Caddy.
12. Kiểm tra trạng thái Caddy.
13. Kiểm tra HTTPS.
14. Hiển thị kết quả.
15. Lưu Renewal History.

Ví dụ quy trình Certbot Standalone:

    systemctl stop caddy
    certbot renew
    systemctl start caddy

Có thể sử dụng Certbot pre-hook, post-hook và deploy-hook phù hợp.

Ví dụ:

    certbot renew \
      --pre-hook "systemctl stop caddy" \
      --post-hook "systemctl start caddy"

Yêu cầu đặc biệt:

- Nếu Certbot Renew thất bại, vẫn phải khôi phục Caddy.
- Nếu ứng dụng bị đóng, vẫn phải khôi phục Caddy.
- Nếu Android chuyển sang chế độ nền, tác vụ trên VPS vẫn phải có khả năng hoàn tất.
- Nếu mất kết nối SSH, tác vụ trên VPS vẫn phải có cơ chế phục hồi.
- Nếu không có Certificate cần Renew, tránh Stop Caddy không cần thiết.
- Nếu Caddy đã dừng trước khi thực hiện tác vụ, mặc định giữ nguyên trạng thái ban đầu.
- Nếu Caddy không khởi động lại được, hiển thị Critical Error và hỗ trợ Recovery.
- Không tự động lặp lại Renew vô hạn.
- Không thực hiện nhiều Certbot Renew trên cùng một Node đồng thời.

Triển khai cơ chế recovery phía VPS bằng script tạm thời có xử lý lỗi, trap và systemd transient unit hoặc cơ chế tương đương.

Không phụ thuộc hoàn toàn vào kết nối SSH của ứng dụng để khôi phục Caddy.

Cho phép truy vấn trạng thái tác vụ sau khi Reconnect.

Cung cấp ba chế độ Renew:

- Smart Renew: tự phát hiện có cần Stop Caddy hay không.
- Stop Caddy + Renew + Start Caddy.
- Renew Without Stopping Caddy.

Với DNS-01 hoặc Webroot được cấu hình phù hợp, không Stop Caddy nếu không cần thiết.

Với Certificate đã được Renew thành công nhưng Caddy vẫn đang chạy, sử dụng deploy-hook hoặc cơ chế Reload phù hợp để Caddy đọc lại Certificate mới.

Không đặt quyền SSL Private Key thành 777 hoặc cho phép mọi người dùng đọc Private Key.

## 13. Auto Renewal Manager

Tạo mục quản lý lịch tự động gia hạn SSL.

Chức năng:

- Check Existing Certbot Timer.
- Enable Auto Renewal.
- Disable Auto Renewal.
- Edit Renewal Schedule.
- Check Next Renewal.
- Check Last Renewal.
- Run Renewal Now.
- Test Renewal.
- View Timer Logs.
- View Renewal History.
- Check Duplicate Schedules.

Hỗ trợ:

- Systemd Timer.
- Cron nếu hệ thống không có timer phù hợp.
- Certbot Renewal Hooks.

Ưu tiên tận dụng Certbot Timer hiện có.

Không tạo thêm Cron hoặc Systemd Timer trùng lịch.

Auto Renewal phải hoạt động trên VPS ngay cả khi ứng dụng Windows và Android không mở.

## 14. Port Manager

Tạo mục Ports riêng.

Tự động liệt kê các port đang lắng nghe trên VPS.

Sử dụng các lệnh phù hợp như:

`ss -lntup`

Hiển thị:

- Port.
- Protocol.
- Listen Address.
- Process Name.
- PID.
- Service Name nếu xác định được.
- Domain đang sử dụng port.
- IPv4/IPv6.
- Local Availability.
- External Reachability nếu kiểm tra được.

Chức năng:

- Refresh Ports.
- Search Port.
- Filter Port.
- Check Port.
- Check Port Conflict.
- Check Backend Response.
- Check Listening Service.
- Check Firewall.
- Copy Port.
- Add Domain from Port.
- Map Port to Domain.

Phân biệt port đang lắng nghe nội bộ và port có thể truy cập từ Internet.

Không quét port trên máy chủ không thuộc phạm vi Node được người dùng quản lý.

Không tự động Kill Process hoặc mở Firewall Port.

## 15. DNS Manager & Domain Health Check

Tạo công cụ kiểm tra DNS đầy đủ.

Hỗ trợ:

- A Record.
- AAAA Record.
- CNAME.
- TXT.
- NS.
- CAA.
- DNS Resolution.
- DNS Propagation Check.
- IPv4/IPv6 Check.
- Domain IP Comparison.
- Cloudflare Proxy Detection nếu xác định được.

Cho phép kiểm tra qua:

- System DNS.
- Cloudflare DNS 1.1.1.1.
- Google DNS 8.8.8.8.
- Quad9 DNS 9.9.9.9.

Không kết luận DNS sai chỉ vì IP trả về khác IP VPS khi Domain sử dụng CDN hoặc Proxy.

Domain Health Check:

- DNS Check.
- HTTP Check.
- HTTPS Check.
- SSL Check.
- Backend Check.
- Reverse Proxy Check.
- Redirect Check.
- Response Time.
- HTTP Status Code.
- Connection Timeout.
- TLS Handshake.
- Certificate Hostname Validation.
- IPv4/IPv6 Connectivity.

Nhận diện và hiển thị lỗi:

- 400 Bad Request.
- 403 Forbidden.
- 404 Not Found.
- 500 Internal Server Error.
- 502 Bad Gateway.
- 503 Service Unavailable.
- 504 Gateway Timeout.
- DNS Resolution Failed.
- Connection Refused.
- Connection Timeout.
- SSL Expired.
- SSL Hostname Mismatch.
- SSL Chain Error.

Hỗ trợ Check All Domains và kiểm tra từng Domain.

Giới hạn số tác vụ kiểm tra đồng thời.

## 16. Caddyfile Advanced Editor

Xây dựng trình chỉnh sửa Caddyfile trực tiếp.

Chức năng:

- Syntax Highlighting.
- Line Numbers.
- Search.
- Find and Replace.
- Undo/Redo.
- Auto Indent.
- Auto Completion nếu khả thi.
- Format Caddyfile.
- Validate Config.
- Config Diff.
- Save.
- Save & Reload.
- Save & Restart.
- Reload File.
- Backup File.
- Restore File.
- Import File.
- Export File.
- Copy Configuration.

Hỗ trợ chỉnh sửa các file được import từ Caddyfile.

Nếu có thay đổi chưa lưu, cảnh báo trước khi đóng ứng dụng hoặc chuyển Node.

Không tự động Reload khi người dùng đang nhập cấu hình.

## 17. Backup & Restore

Tạo hệ thống sao lưu cấu hình đầy đủ.

Hỗ trợ:

- Auto Backup.
- Manual Backup.
- Backup Before Add Domain.
- Backup Before Edit Domain.
- Backup Before Delete Domain.
- Backup Before Import Configuration.
- Backup Before Update Caddy.
- Backup Before Edit Certificate Configuration.
- Restore Backup.
- Delete Backup.
- Rename Backup.
- Download Backup.
- Compare Backup.
- Backup History.
- Backup Retention.

Mỗi Backup lưu:

- Node.
- Timestamp.
- File Path.
- File Checksum.
- Action Type.
- Description.
- Configuration Version.

Sao lưu Caddyfile cùng các file import bị ảnh hưởng.

Khôi phục Backup phải Validate trước khi áp dụng.

Backup chứa thông tin bí mật phải được mã hóa và bảo vệ quyền truy cập.

Không tự động xóa SSL Certificate hoặc Private Key trong quá trình dọn Backup.

## 18. SSH Terminal

Tạo SSH Terminal tích hợp.

Chức năng:

- Open Terminal.
- Multiple Terminal Sessions.
- Multiple Nodes.
- Reconnect.
- Copy/Paste.
- Clear Terminal.
- Command History.
- Resize Terminal.
- Fullscreen.
- Disconnect.
- ANSI Colors.
- PTY Support.

Android hỗ trợ bàn phím bổ sung:

- Ctrl.
- Alt.
- Esc.
- Tab.
- Arrow Keys.
- Home.
- End.
- Page Up.
- Page Down.

Không lưu Password, Token hoặc Private Key vào Command History.

## 19. System Logs & Activity Logs

Hiển thị log theo thời gian thực.

Hỗ trợ:

- Caddy Logs.
- Certbot Logs.
- SSH Logs.
- Application Logs.
- Renewal Logs.
- Service Logs.
- Configuration Logs.
- Error Logs.
- Recovery Logs.

Chức năng:

- Live Logs.
- Pause Logs.
- Resume Logs.
- Search Logs.
- Filter Logs.
- Copy Logs.
- Export Logs.
- Clear Local Logs.
- Refresh Logs.

Log Level:

- DEBUG.
- INFO.
- WARNING.
- ERROR.
- CRITICAL.
- SUCCESS.

Mỗi tác vụ hiển thị:

- Node.
- Action.
- Start Time.
- End Time.
- Duration.
- Progress.
- Exit Code.
- stdout.
- stderr.
- Result.

Tự động che Password, Token, Private Key và các thông tin nhạy cảm trước khi ghi log.

Không xóa log trên VPS khi người dùng bấm Clear Local Logs.

## 20. Task Manager

Quản lý tất cả tác vụ đang chạy.

Hỗ trợ:

- Running Tasks.
- Pending Tasks.
- Completed Tasks.
- Failed Tasks.
- Cancelled Tasks.
- Retry Task.
- Cancel Task.
- View Task Details.
- Reconnect Task.
- Recover Task.
- Clear Task History.

Hiển thị tiến trình thực tế:

- Connecting SSH.
- Checking Configuration.
- Creating Backup.
- Validating.
- Applying Configuration.
- Reloading Caddy.
- Stopping Caddy.
- Renewing SSL.
- Starting Caddy.
- Checking Domain.
- Completed.

Sử dụng async Rust để không làm treo giao diện.

Không giả lập phần trăm tiến trình khi không thể xác định tiến trình thực tế.

Sử dụng trạng thái indeterminate đối với tác vụ không xác định được phần trăm.

Không cho phép hủy tác vụ tại bước nguy hiểm nếu việc hủy có thể khiến Caddy không hoạt động.

## 21. Notification Manager

Hỗ trợ thông báo:

- Node Offline.
- SSH Connection Failed.
- Caddy Stopped.
- Caddy Reload Failed.
- Domain Down.
- Backend Unavailable.
- SSL Expiring Soon.
- SSL Expired.
- Certbot Renew Success.
- Certbot Renew Failed.
- Backup Created.
- Configuration Applied.
- Recovery Failed.

Windows hỗ trợ Native Notification.

Android hỗ trợ Notification với quyền phù hợp.

Cho phép Enable/Disable từng loại Notification.

Thông báo giám sát chỉ hoạt động khi ứng dụng hoặc cơ chế giám sát được phép thực thi. Không giả định Android luôn cho phép ứng dụng chạy nền liên tục.

## 22. UI/UX Design

Thiết kế chuyên nghiệp, tối giản, hiện đại, mang phong cách ứng dụng quản lý Cloud Infrastructure.

Tên ứng dụng: STA Proxy Manager.

Màu sắc:

- Primary: Blue.
- Secondary: Cyan.
- Success: Green.
- Warning: Amber.
- Error: Red.
- Dark Background: Dark Navy hoặc Slate.

Hỗ trợ:

- Dark Mode.
- Light Mode.
- System Theme.
- Tiếng Việt.
- English.
- Responsive Layout.
- Desktop Layout.
- Mobile Layout.
- Tablet Layout.
- Landscape Mode.
- Loading Skeleton.
- Empty State.
- Error State.
- Confirmation Dialog.
- Toast Notification.
- Tooltip.
- Search.
- Filter.
- Pagination.

Sidebar Windows:

**GENERAL**

- Dashboard.
- Nodes.
- SSH Keys.

**CADDY MANAGEMENT**

- Domains.
- Reverse Proxy.
- Caddy Service.
- Caddyfile Editor.
- Ports.
- DNS Checker.

**SSL MANAGEMENT**

- SSL Certificates.
- Certbot Manager.
- Auto Renewal.

**TOOLS**

- SSH Terminal.
- Backup & Restore.
- Task Manager.
- Activity Logs.

**SYSTEM**

- Settings.
- About.
- Check Update.

Android sử dụng Bottom Navigation hoặc Navigation Drawer phù hợp với màn hình nhỏ.

Không thu nhỏ nguyên giao diện Desktop để sử dụng trên điện thoại.

Có Node Selector để chuyển đổi nhanh giữa nhiều VPS.

Mỗi màn hình phải hiển thị rõ Node hiện tại nhằm tránh chỉnh sửa nhầm VPS.

## 23. Settings

Hỗ trợ:

- Language.
- Theme.
- Default SSH Port.
- SSH Timeout.
- SSH Keep Alive.
- Auto Reconnect.
- Refresh Interval.
- Default Caddyfile Path.
- Default Service Name.
- Default Backend IP.
- Default SSL Provider.
- Backup Retention.
- Log Retention.
- Notification Settings.
- Security Settings.
- App Lock.
- Import Settings.
- Export Settings.
- Reset Settings.
- Clear Cache.
- Check Update.

Hỗ trợ App Lock bằng:

- PIN.
- Password.
- Windows Hello nếu khả thi.
- Android Biometrics nếu thiết bị hỗ trợ.

Cho phép tự khóa ứng dụng khi không sử dụng.

## 24. Security Requirements

Yêu cầu bảo mật bắt buộc:

- SSH Host Key Verification.
- Hiển thị Fingerprint khi kết nối lần đầu.
- Cảnh báo nếu SSH Host Key thay đổi.
- Không tự động bỏ qua Host Key Verification.
- Không lưu Password plaintext.
- Không lưu Private Key plaintext.
- Không lưu Passphrase plaintext.
- Mã hóa dữ liệu nhạy cảm.
- Sử dụng Secure Storage theo từng hệ điều hành.
- Không gửi thông tin SSH tới bên thứ ba.
- Không sử dụng Analytics hoặc Telemetry mặc định.
- Validate toàn bộ dữ liệu đầu vào.
- Ngăn Command Injection.
- Ngăn Path Traversal.
- Ngăn Caddyfile Injection từ dữ liệu form.
- Không ghép dữ liệu không tin cậy trực tiếp vào shell command.
- Kiểm soát quyền gọi Tauri Commands.
- Áp dụng Tauri Capabilities và Content Security Policy.
- Không cấp quyền Shell hoặc File System không giới hạn cho Frontend.
- Giới hạn quyền sudo cần thiết.
- Không tự động chỉnh sudoers.
- Không yêu cầu người dùng tắt SSH Security.
- Không tự động mở port SSH hoặc Firewall.
- Không tải và thực thi script không rõ nguồn gốc.
- Không Hardcode Secret trong source code.

Các thao tác Delete, Stop Service, Restart, Force Renew, Restore Backup, Revoke Certificate và Update phải có xác nhận phù hợp.

Không yêu cầu xác nhận lặp lại không cần thiết đối với các bước nội bộ của một tác vụ đã được người dùng chấp thuận.

## 25. Database Architecture

Sử dụng SQLite để lưu metadata cục bộ.

Thiết kế các bảng:

- nodes.
- ssh_keys.
- node_groups.
- known_hosts.
- domains.
- certificates.
- backups.
- tasks.
- activity_logs.
- renewal_history.
- health_checks.
- notifications.
- app_settings.

Sử dụng migration có version.

Thông tin nhạy cảm chỉ lưu reference đến Secure Storage hoặc dữ liệu đã được mã hóa an toàn.

Dữ liệu Domain và Certificate cục bộ chỉ là cache.

Cấu hình thực tế trên VPS là nguồn dữ liệu chính.

Không áp dụng dữ liệu cache cũ lên VPS mà chưa kiểm tra cấu hình mới nhất.

## 26. Rust Project Architecture

Tổ chức mã nguồn rõ ràng theo module.

    STA-Proxy-Manager/
    ├── src/
    │   ├── components/
    │   ├── pages/
    │   ├── hooks/
    │   ├── layouts/
    │   ├── services/
    │   ├── stores/
    │   ├── types/
    │   └── locales/
    ├── src-tauri/
    │   ├── src/
    │   │   ├── commands/
    │   │   ├── core/
    │   │   ├── ssh/
    │   │   ├── ssh_keys/
    │   │   ├── nodes/
    │   │   ├── caddy/
    │   │   ├── caddy_parser/
    │   │   ├── certbot/
    │   │   ├── certificates/
    │   │   ├── domains/
    │   │   ├── dns/
    │   │   ├── ports/
    │   │   ├── backup/
    │   │   ├── database/
    │   │   ├── security/
    │   │   ├── monitoring/
    │   │   ├── notifications/
    │   │   ├── terminal/
    │   │   ├── tasks/
    │   │   ├── recovery/
    │   │   ├── platform/
    │   │   ├── models/
    │   │   ├── errors/
    │   │   ├── utils/
    │   │   └── lib.rs
    │   ├── capabilities/
    │   ├── migrations/
    │   ├── icons/
    │   ├── Cargo.toml
    │   └── tauri.conf.json
    ├── tests/
    ├── scripts/
    ├── docs/
    ├── .github/workflows/
    ├── package.json
    └── README.md

Có thể điều chỉnh cấu trúc nếu cần nhưng phải đảm bảo code dễ bảo trì và mở rộng.

## 27. Build Windows EXE

Hỗ trợ:

- Windows 10.
- Windows 11.
- x86_64.
- ARM64 nếu thư viện tương thích.
- Executable.
- NSIS Setup EXE.
- MSI tùy chọn.
- Portable Version nếu triển khai được.

Thiết lập App Icon, Product Name, Version, Publisher và Application Identifier.

Hỗ trợ build bằng:

`npm run tauri build`

Tạo script build Windows tự động.

Kiểm tra Rust, Cargo, Node.js, Microsoft C++ Build Tools và WebView2 trước khi build.

## 28. Build Android APK

Hỗ trợ Android Smartphone và Tablet.

Ưu tiên:

- ARM64-v8a.
- ARMv7 nếu tương thích.
- x86_64 cho Emulator.
- Universal APK nếu cần.

Hỗ trợ:

- Android App Icon.
- Splash Screen.
- Adaptive Icon.
- Internet Permission.
- Secure Storage.
- File Picker.
- Notification Permission.
- Native Keyboard.
- Biometric Authentication nếu hỗ trợ.

Sử dụng Tauri Android Build.

Các lệnh tham khảo:

`npm run tauri android init`

`npm run tauri android dev`

`npm run tauri android build -- --apk`

Tạo APK Release được ký hợp lệ bằng keystore do người dùng cung cấp hoặc tạo an toàn.

Không lưu mật khẩu keystore hoặc signing key vào Git.

Có thể xuất thêm AAB để phát hành Google Play.

Tạo script kiểm tra JDK, Android SDK, Android NDK, Gradle và Rust Android Targets.

## 29. Testing & Quality Assurance

Bắt buộc viết:

- Rust Unit Tests.
- Integration Tests.
- Caddyfile Parser Tests.
- SSH Connection Tests.
- SSH Key Validation Tests.
- Domain Validation Tests.
- Certbot Output Parser Tests.
- Database Migration Tests.
- Backup/Restore Tests.
- Security Tests.
- Frontend Tests.
- Android Build Tests.
- Windows Build Tests.

Kiểm tra các trường hợp:

- SSH Password sai.
- SSH Key sai.
- Key có Passphrase.
- Host Key thay đổi.
- SSH mất kết nối.
- VPS Offline.
- Caddy chưa cài.
- Certbot chưa cài.
- Caddyfile không tồn tại.
- Caddyfile không hợp lệ.
- Caddyfile có nhiều file import.
- Domain bị trùng.
- Port không hợp lệ.
- Backend Offline.
- DNS chưa trỏ đúng.
- Certificate hết hạn.
- Certificate chưa đến hạn Renew.
- Certbot Renew thất bại.
- Caddy Stop thất bại.
- Caddy Start thất bại.
- Mất SSH khi đang Renew.
- Ứng dụng Android bị đóng khi đang Renew.
- Rollback thất bại.
- Permission Denied.
- Cấu hình bị thay đổi đồng thời.
- Command Injection.
- Path Traversal.

Sử dụng môi trường VPS thử nghiệm hoặc môi trường Linux cô lập cho Integration Test.

Không thực hiện thao tác phá hủy trên VPS production trong quá trình test.

Chạy:

`cargo fmt --all -- --check`

`cargo clippy --all-targets -- -D warnings`

`cargo test`

`npm run build`

Kiểm tra toàn bộ lỗi biên dịch và dependency.

## 30. Yêu cầu dành cho AI Coding Agent

Bạn là Senior Rust Engineer, Software Architect, DevOps Engineer và UI/UX Engineer.

Hãy trực tiếp thực hiện dự án trong workspace hiện tại.

- Kiểm tra toàn bộ project trước khi thay đổi.
- Nếu workspace chưa có project, tự khởi tạo.
- Nếu project đã tồn tại, giữ lại các thành phần hoạt động tốt.
- Tự tạo kiến trúc dự án.
- Tự cài dependency cần thiết.
- Tự viết source code đầy đủ.
- Tự tạo database migration.
- Tự tạo giao diện.
- Tự tích hợp Rust Backend.
- Tự kết nối các chức năng Frontend và Backend.
- Tự chạy terminal.
- Tự kiểm tra và sửa lỗi build.
- Tự chạy test.
- Tự tối ưu hiệu năng.
- Tự tạo tài liệu sử dụng.
- Tự tạo script build.
- Tự cấu hình Windows và Android.
- Tự kiểm tra dependency compatibility.
- Tự hoàn thiện từng module.

Không chỉ trả lời bằng hướng dẫn hoặc code mẫu.

Không chỉ tạo giao diện tĩnh.

Không tạo nút bấm không hoạt động.

Không sử dụng Mock Data trong phiên bản Release.

Không để TODO cho các tính năng bắt buộc.

Không giả vờ một chức năng đã hoàn thành nếu chưa thực hiện.

Không bỏ qua lỗi build.

Không xóa source code đang hoạt động nếu chưa cần thiết.

Không thay đổi thông tin đăng nhập hoặc cấu hình VPS production khi chưa được người dùng cho phép.

Chỉ hỏi người dùng khi gặp thông tin bắt buộc không thể tự xác định hoặc thao tác có rủi ro cao.

Các quyết định kỹ thuật thông thường được tự chủ động lựa chọn.

## 31. Lộ trình triển khai

Phase 1: Project Foundation, Rust Core, Database, Secure Storage, UI Layout.

Phase 2: Node Manager, SSH Connection, SSH Key Manager, Authentication.

Phase 3: Caddy Manager, Caddyfile Parser, Config Editor.

Phase 4: Domain Manager, Reverse Proxy, Add/Edit/Delete, Validate, Backup và Rollback.

Phase 5: SSL Manager, Certbot Manager, Renew Workflow, Recovery, Auto Renewal.

Phase 6: DNS Checker, Port Manager, Domain Health Check.

Phase 7: SSH Terminal, Task Manager, Logs, Notifications.

Phase 8: Responsive UI, Android Compatibility, Security Hardening.

Phase 9: Testing, Bug Fixing, Performance Optimization.

Phase 10: Build Windows EXE, Android APK và hoàn thiện tài liệu.

Sau mỗi Phase phải kiểm tra compile, test, cập nhật tiến trình và tiếp tục Phase tiếp theo nếu không có blocker.

## 32. Kết quả bàn giao

Khi hoàn thành phải cung cấp:

- Full Source Code.
- Windows EXE.
- Windows Setup EXE.
- Android APK.
- README.md.
- Installation Guide.
- User Guide.
- Build Guide.
- Security Documentation.
- Architecture Documentation.
- Database Documentation.
- Test Report.
- Changelog.
- Danh sách chức năng đã hoàn thành.
- Danh sách lỗi hoặc giới hạn còn tồn tại nếu có.

Đưa các file build vào thư mục dist/release với tên rõ ràng.

Ví dụ:

- STA-Proxy-Manager-Windows-x64.exe
- STA-Proxy-Manager-Windows-x64-Setup.exe
- STA-Proxy-Manager-Android-arm64.apk
- STA-Proxy-Manager-Android-Universal.apk

Không báo hoàn thành nếu chưa xác minh artifact thực sự tồn tại và build thành công.

Bắt đầu triển khai dự án ngay trong workspace hiện tại.