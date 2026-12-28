# HungryFish — Cá lớn nuốt cá bé

Game 2D góc nhìn từ trên xuống, chạy native Rust qua Tauri v2. Không cần Node,
không cần bundler: `frontendDist` trỏ thẳng vào `ui/`.

## Chơi

```sh
cargo run                 # bản dev
tools/release.sh 0.2.1 "ghi chú"   # phát hành qua GitHub Actions
```

Điều khiển: WASD / phím mũi tên để bơi, chuột để lái, `Space` (hoặc `J`) để bứt tốc.

## Luật

Năm bậc thức ăn: Cá bột → Cá nhỏ → Cá vược → Cá mập → Cá đèn sâu.
Cá to hơn khoảng 14% thì nuốt được cá bé hơn; ngược lại thì mình thành bữa ăn.
Điểm mạnh thật sự nằm ở AI:

- cá mồi bỏ chạy và **nhớ** hướng chạy thêm 1.5 giây, không đứng khựng lại giữa chừng;
- cá bột/cá nhỏ bơi theo đàn thật (liên kết + thẳng hướng + giữ khoảng cách);
- cá vược phục kích trong rong, chỉ vọt ra khi mồi vào tầm;
- cá mập đi đàn và **bao vây cắt đầu** con mồi thay vì bổ thẳng;
- cá đèn sâu chậm nhưng không bao giờ bỏ cuộc, và phát mồi câu dụ cá nhỏ.

## Máy chủ mô phỏng

`src/game.rs` chạy thế giới ở bước thời gian cố định 1/60 s trên một thread riêng
(`src/main.rs`). Mỗi frame webview gọi `tick` một lần: đẩy input vào, nhận về toàn bộ
rạn san hô dưới dạng JSON nén trong `ArrayBuffer`. Mọi giá trị float đều đi qua
`finite()` nên webview không bao giờ nhận `NaN`.

## Kiểm tra

```sh
cargo test
```

10 test, gồm cả một autopilot tham lam chơi thử 14400 tick để chắc rằng đường cong
trưởng thành vẫn leo được lên bậc cao nhất.

## CI / auto-update

| workflow | khi nào | việc |
| --- | --- | --- |
| `test` | push/PR vào `main` | `cargo build` + `cargo test` |
| `publish` | tag `vX.Y.Z` | build AppImage, ký minisign, tạo Release + `latest.json` |
| `updater-key` | chạy tay 1 lần | sinh cặp khoá updater |

Trong game có nút **Kiểm tra bản mới**: đọc manifest từ Releases, tải AppImage đã ký,
verify chữ ký, ghi đè file `.AppImage` đang chạy và khởi động lại. Bản mới nằm đè lên file
cũ nên tên file vẫn giữ số phiên bản lần đầu tải về; muốn phát hành bản mới thì chạy
`tools/release.sh X.Y.Z` (commit + tag + push, CI lo phần còn lại).

Distro Arch/CachyOS chỉ còn libfuse3, mà runtime của AppImage cần FUSE 2, nên chạy:

```sh
chmod +x HungryFish_0.2.0_amd64.AppImage
./HungryFish_0.2.0_amd64.AppImage --appimage-extract-and-run
```
