# Domain, Caddyfile, Caddy và Certbot — Windows 0.2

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

Danh sách này là certificate do Certbot quản lý; Caddy Automatic HTTPS do Caddy tự gia hạn. Có Renew single/all, Force Renew, Dry Run và cấp mới HTTP-01 Standalone/Webroot. Cấp mới bằng hook directory không lưu hook tạm vào renewal config yêu cầu Certbot 3.2 trở lên. Chứng chỉ DNS-01/wildcard đã có có thể Renew bằng provider plugin đã cài; chưa có form cấp mới DNS-01/Cloudflare.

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
