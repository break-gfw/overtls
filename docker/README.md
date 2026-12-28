# overtls
```bash
# 仅在首次部署时生成，保留文件供后续重启使用。
(umask 077; set -C; token=$(openssl rand -hex 32) && printf '/%s/\n' "$token" > tunnel-path)
docker run --restart always -p 80:80 -p 443:443/tcp -p 443:443/udp --name overtls -e TUNNEL_PATH_FILE=/run/secrets/tunnel-path -v "$PWD/tunnel-path:/run/secrets/tunnel-path:ro" -v /cert:/cert -v /web:/web -itd chengxudong2020/overtls
```

# 参数说明
- `-p` 当端口映射到宿主机443 tcp和udp端口的情况下支持http3
- `-v 证书所在目录` 一定要映射到 /cert容器目录 证书目录中必须存在私钥 `privkey.pem` 公钥 `fullchain.pem` 若名字不对请改名
- `-v web静态文件所在目录` 其中必须为包含 `index.php`, `index.html`, `index.htm`, `index.nginx-debian.html`
  中任何一个为默认首页, 请自行从网上下载之后放入目录重启容器或者新建容器提前備好，映射之后的容器的目录必须是 `/web`
- 必须设置 `TUNNEL_PATH_FILE`（优先）或 `TUNNEL_PATH`。每个路径须以 / 开头和结尾，中间为 32 至 128 个随机英文字母、数字、下划线或短横线。多个路径用英文逗号分隔，不加空格。请将路径安全地同步到客户端，勿将密钥文件放在网站目录中。
