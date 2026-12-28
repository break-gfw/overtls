# overtls_caddy
```bash
# 仅在首次部署时生成，保留文件供后续重启使用。
(umask 077; set -C; token=$(openssl rand -hex 32) && printf '/%s/\n' "$token" > tunnel-path)
docker run -itd  --restart always --name overtls -p 443:443 -e DOMAIN_NAME=域名 -e TUNNEL_PATH_FILE=/run/secrets/tunnel-path -v "$PWD/tunnel-path:/run/secrets/tunnel-path:ro"  -v /web:/web chengxudong2020/overtls_caddy:latest
```

# 參數說​​明
-v /web 可選建議設定web靜態檔案所在目錄其中必須為包含index.php index.html index.htm index.nginx-debian.html 任何一個為預設首頁請自己從網上下載之後放入目錄重啟容器或者新建容器提前放好，映射之後的容器的目錄必須是/web
- 必须设置 `TUNNEL_PATH_FILE`（优先）或 `TUNNEL_PATH`。每个路径须以 / 开头和结尾，中间为 32 至 128 个随机英文字母、数字、下划线或短横线。多个路径用英文逗号分隔，不加空格。请将路径安全地同步到客户端，勿将密钥文件放在网站目录中。
-e DOMAIN_NAME 必須配置否則無法啟動 域名，需要配置解析
