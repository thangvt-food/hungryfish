# Quy ước làm việc trên máy này

## Cửa sổ test

Mọi cửa sổ app do tôi launch để kiểm tra phải nằm ở **workspace 100**, không chen vào
workspace 1–4 đang dùng. Hyprland 0.57 ở đây dùng config Lua nên `hyprctl dispatch`
bị bọc thành `hl.dispatch(<lua>)` — chuỗi dispatcher kiểu cũ không còn tác dụng:

```sh
hyprctl dispatch 'hl.dsp.focus({ workspace = 100 })'                     # nhảy tới
hyprctl dispatch 'hl.dsp.exec_raw("/path/app &")'                        # mở tại ws đang nhìn
hyprctl dispatch 'hl.dsp.window.move({ workspace = 100, follow = false })'  # dời cửa sổ đang focus
```

Chụp màn hình: `grim -g "X,Y WxH" out.png` (chữ `x`, không dùng dấu phẩy).
Sau khi chụp thì `focus({ workspace = <ws cũ> })` trả lại màn hình cho người dùng.

## Bàn phím / chuột giả lập

Không có `xdotool`, `wtype`, `ydotool` → không bấm phím hộ được. Những thứ chỉ xảy ra
sau một cú bấm (dash, nút cập nhật) thì xác nhận bằng unit test hoặc nhờ người dùng bấm.

## Build

Máy này yếu: build release mất hàng chục phút, nên để GitHub Actions làm
(`tools/release.sh X.Y.Z` → tag → AppImage ký khoá + `latest.json`). Ở local chỉ chạy
`cargo build` / `cargo test`. AppImage cần `--appimage-extract-and-run` vì hệ thống chỉ
còn libfuse3. `pkill -f hungryfish` sẽ giết luôn shell đang chạy lệnh đó — dùng `pkill -x`.
