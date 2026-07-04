#!/bin/sh
# 启动 NES 模拟器窗口
# 禁用输入法，避免 minifb 的 XOpenIM 在 nix-shell 下失败
export XMODIFIERS=@im=none
export GTK_IM_MODULE=none
export QT_IM_MODULE=none
exec cargo run -- view "$@"
