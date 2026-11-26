# Domain, Caddyfile, Caddy và Certbot — Windows/Android 0.1.0

## Xóa chứng chỉ Certbot

Trong SSL/Certbot, chọn Xóa chứng chỉ và xác nhận tên chứng chỉ/Node. Tác vụ chạy độc lập trên VPS: kiểm tra Caddyfile đã adapt (bao gồm import), từ chối nếu còn tham chiếu chứng chỉ, tạo backup mã hóa và kiểm tra giải mã trước khi dừng Caddy. Sau đó chạy `certbot delete --non-interactive --cert-name`, xác minh đã xóa, validate Caddy và khởi động lại nếu trước đó đang chạy. Caddy vốn đã dừng được giữ nguyên. Thất bại sau khi bắt đầu xóa sẽ khôi phục chứng chỉ từ backup và thử phục hồi Caddy; nếu không phục hồi được, trạng thái là critical. Xem kết quả trong Task Manager; danh sách chứng chỉ được tải lại khi tác vụ kết thúc.

Backup chọn lọc live/archive/renewal được giữ trong task directory ở `/var/lib/sta-proxy-manager/tasks/<id>/certificate.tar.enc`, khóa root-only bên cạnh. Đây là backup phục hồi khi tác vụ lỗi, không phải bản export portable. Thao tác này không thu hồi chứng chỉ tại CA, không sửa Domain/Caddyfile và không xóa cấu hình Cloudflare chung. Cần Bash, tar, OpenSSL, Certbot và Caddy trên VPS.

## Quyền trên VPS

Các thao tác quản trị dùng SSH đã xác minh Host Key, với root hoặc sudo. Có thể nhập Sudo Password riêng trong form Node, gồm cả khi SSH dùng private key. Nếu để trống, ứng dụng dùng passwordless sudo; không chỉnh sudoers. Password đi qua stdin, không đưa vào command line.

Tác vụ ghi yêu cầu Linux/systemd, `systemd-run` với hỗ trợ output append, `flock`, Caddy, coreutils và OpenSSL. Luồng Certbot yêu cầu Certbot và `ss`. App không tự cài/update package hoặc mở firewall trong các thao tác này. Thiếu cơ chế chạy độc lập thì app từ chối trước khi dừng Caddy.

## Domain và Caddyfile

1. Chọn đúng Node; mở Domains hoặc Caddyfile Editor.
2. App đọc cấu hình hiện tại và các import dưới cây thư mục Caddyfile.
3. Thêm/sửa/xóa Domain, hoặc sửa nội dung bằng Advanced Editor.
4. Bấm Validate & Preview. App đọc lại dữ liệu mới, so checksum, dựng staging tree và gọi Caddy validate.
5. Xem diff; chọn Save only, Save & Reload hoặc Save & Restart, rồi xác nhận.
6. Mở Task Manager để xem kết quả thực tế trên VPS.

Editor có syntax highlighting, line numbers, Ctrl+F/find-replace, undo/redo, indent và gợi ý directive. Format gọi `caddy fmt` của Node. Gõ văn bản không tự lưu/reload. App cảnh báo khi đóng/chuyển trang/đổi Node trong lúc editor chưa lưu.

Sửa form Domain chỉ tác động các range đã nhận diện, giữ comment và các byte không liên quan. Block phức tạp được chuyển sang Advanced Editor. Form hỗ trợ nhiều domain/upstream, IPv4/IPv6, backend HTTP/HTTPS, compression/access logs và bốn SSL mode: Caddy Auto, HTTP Only, Certbot certificate path, Custom certificate path. Không tự cấp thêm quyền đọc SSL private key.

Mỗi lần áp dụng kiểm tra lại toàn bộ checksum của graph và danh sách file, lock chung trên VPS, backup, validate staging, ghi bằng rename file tạm cùng thư mục, validate cấu hình thật và thực hiện service action đã chọn. Reload lỗi không kích hoạt Restart. Nếu lỗi sau khi đã ghi, recovery khôi phục file cũ, validate và phục hồi dịch vụ trước đó khi cần.

Giới hạn hiện tại: tối đa 128 file, tổng graph 8 MiB, mỗi file 1 MiB; chỉ stage file import dưới thư mục gốc cấu hình. Dynamic/environment import paths, file ngoài cây thư mục, symlink cần thay thế và một số cú pháp Caddy nâng cao bị từ chối thay vì đoán/chỉnh phá cấu hình. Import mới phải đã được tải/review trong graph. Các site nhiều directive vẫn có thể sửa bằng editor nếu graph được lexer hỗ trợ. Chưa có quản lý tạo/xóa file import độc lập.

Validation thành công xác nhận Caddy chấp nhận cấu hình; không đồng nghĩa DNS, backend hay HTTPS Internet đã được kiểm tra. Các health checks đầy đủ vẫn là phần tiếp theo.

## Backup

Backup graph nằm dưới `/var/lib/sta-proxy-manager/backups/<id>`. Payload được mã hóa AES-256-CBC/PBKDF2 bằng key ngẫu nhiên root-only tại `/var/lib/sta-proxy-manager/backup.key`, có checksum manifest. Sau mã hóa, app giải mã kiểm chứng lại trước khi ghi cấu hình thật. Không chỉ dựa vào exit code của OpenSSL.

Root task directory có mode 0700, key mode 0600. Các file staging/rollback trong lúc thao tác chỉ root truy cập; chúng được dọn khi thành công/rollback hoàn tất. Nếu recovery lỗi, bản rollback cần thiết được giữ lại dưới quyền root để phục hồi tiếp. Không xóa key hoặc backup riêng khi chưa có bản sao an toàn.

Backup & Restore hiển thị diff và validate trước khi khôi phục. Không xóa certificate, private key, backend service hoặc DNS record. File đã bị xóa hoặc di chuyển khỏi cây cấu hình cần được xem xét thủ công. Chưa có retention/download backup tự động.

## Điều khiển Caddy

Start, Stop, Reload, Restart, Enable, Disable có hộp xác nhận chỉ rõ Node/service. Start/Reload/Restart validate trước; Stop kiểm tra dịch vụ đã dừng. Các lệnh chạy thành tác vụ trên VPS, kết quả nằm trong Task Manager. Validate riêng không đổi trạng thái dịch vụ.

## SSL / Certbot

Danh sách này là certificate do Certbot quản lý; Caddy Automatic HTTPS do Caddy tự gia hạn. Có Renew single/all, Force Renew, Dry Run và cấp mới HTTP-01 Standalone/Webroot. Cấp mới standalone có pre-step trực tiếp để hỗ trợ cả Certbot cũ không chạy directory hooks cho certonly, không lưu hook tạm vào renewal config. Chứng chỉ DNS-01/wildcard đã có có thể Renew bằng provider plugin đã cài; có form DNS-01/Cloudflare để cấp mới cả wildcard.

Ba chế độ gia hạn:

- Smart: chỉ chuẩn bị dừng Caddy cho standalone.
- Stop Caddy + Renew + Restore: dừng khi Certbot thực sự thử gia hạn.
- Without Stopping: app không chủ động dừng Caddy.

Hook có sẵn của người dùng được giữ nguyên. Hook tạm của STA có ID riêng, chỉ chạy khi environment task trùng khớp và được dọn cuối tác vụ. Các hook cấu hình sẵn vẫn có thể thực hiện hành vi riêng của người quản trị.

Trước khi Stop, cấu hình Caddy hiện tại được validate. Không có certificate đến hạn thì Certbot không chạy pre-hook, nên không dừng Caddy vô ích. Khi đã dừng, post-hook, shell trap và systemd ExecStopPost đều có đường phục hồi. Caddy ban đầu không chạy thì app không tự Start nó. Gia hạn DNS/Webroot thành công dùng deploy-hook để reload khi phù hợp.

App so fingerprint certificate trước/sau, kết hợp exit code và lỗi hook để phân biệt succeeded, no_change, partial, failed, critical và dry_run_succeeded. Recovery chỉ khôi phục Caddy/cấu hình; không thực hiện lại Certbot Renew và không tự retry vô hạn.

## Task Manager / reconnect

Task scripts, trạng thái và log nằm tại `/var/lib/sta-proxy-manager/tasks/<id>`. `systemd-run` chạy công việc độc lập với session SSH. Đóng app hoặc mất SSH không phải cơ chế hủy tác vụ. Sau khi mở lại/kết nối lại, chọn Node và bấm tải Task Manager để xem trạng thái thực tế; không giả lập phần trăm.

Recovery chỉ được gọi khi unit đã ngừng chạy và không có tác vụ khác giữ lock. Danh sách hiện tải tối đa 50 task gần nhất. Không có nút hủy bước nguy hiểm. Cơ chế transient unit không cam kết phục hồi tự động sau khi VPS reboot/mất điện; khi đó phải kiểm tra và dùng Recovery thích hợp.

Các ca lỗi đã được kiểm tra bằng shell fixtures cô lập; systemctl/ACME dùng stub trong test. Chưa thực thi ghi cấu hình, Stop/Restart hoặc Renew trên VPS production của người dùng.


## Cloudflare DNS-01

Chọn DNS-01 Cloudflare trong Issue Certificate. Token cần Zone:DNS:Edit trên đúng zone; phải cài package plugin tương thích với Certbot. Không trộn plugin apt với Certbot cài qua snap/pip/custom. Token được mã hóa AES/PBKDF2 trên VPS, chỉ stream qua SSH khi thiết lập; không ghi vào task script hoặc Cloud Workspace. File credentials plaintext chỉ được materialize vào /run/sta-cloudflare trên tmpfs/ramfs, mode 0600; hook post/recovery xóa sau khi dùng. Key và ciphertext root-only tại /etc/letsencrypt/sta-cloudflare. Persistent decrypt/cleanup hooks cho phép Certbot renewal dùng lại credentials; manager lịch và deploy policy tự động nâng cao vẫn là phần tiếp theo.

## Health / Package / App Lock

DNS/HTTPS Health kiểm tra A/AAAA/CNAME/TXT/NS/CAA qua Cloudflare, Google, Quad9, TCP fallback khi UDP truncated; System DNS; HTTP/HTTPS và redirect chain; từng family IPv4/IPv6; TLS 1.2/1.3, hostname/chain/expiry/issuer/serial/SAN; upstream đã nhập từ VPS bằng curl. So sánh resolver/IP có ghi rõ CDN/geographic balancing không đồng nghĩa DNS sai. Không giả mạo healthy nếu connect/validate lỗi. Đây là báo cáo chẩn đoán theo vantage point, không phải chứng minh truy cập thành công từ mọi nơi hoặc quét mọi cipher/legacy protocol/DNSSEC.

Package Manager hỗ trợ allowlist caddy/certbot/python3-certbot-dns-cloudflare trên Debian/Ubuntu. Xem plan và xác nhận trước khi chạy, backup tar mã hóa có kiểm tra giải mã; apt giữ conf cũ. Caddy dùng signed official Cloudsmith repo; Certbot/plugins dùng signed repositories đã cấu hình. Refuse thay custom Caddy hoặc trộn kênh Certbot. Package scripts có thể restart service; không hứa tự downgrade binary nếu update lỗi. Backup package ở task directory, cần review để restore thủ công.

App Lock dùng PIN/password ít nhất 6 ký tự, Argon2 salted verifier riêng trên thiết bị, idle 1–120 phút và cooldown sau nhiều lần sai. Backend IPC chặn đọc/ghi khi đang khóa, không chỉ che giao diện. Lock không thay thế khóa/mã hóa của hệ điều hành và không chống một người đã kiểm soát chính tài khoản OS hoặc sửa database cục bộ. PIN không được đưa vào Cloud snapshot. Android Keystore / Windows DPAPI vẫn bảo vệ credential độc lập.
