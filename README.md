# Nuono OneBot v11 适配器

[Nuono](https://github.com/xinxiuzhu/nuono) 官方维护的 OneBot v11 协议适配器，基于 `nuono-adapter` SDK 实现，与宿主统一编译、静态链接。

## 能力概览

- 反向 WebSocket 接入：兼容 NapCat、Lagrange、go-cqhttp 等常见 OneBot v11 协议端。
- 统一事件与消息归一化：支持私聊、群聊、频道消息、通知、请求与心跳元事件，保留原生 `@` 标识（兼容数字与字符串 QQ 号）及回复段。
- 完整动作封装：支持消息收发、撤回、点赞、群管理（禁言、踢人、改名片、退群、设管理）、好友与群请求处理及自定义 Action。
- 头像地址解析：按原生纯数字 QQ 账号生成头像源地址，交由 Nuono 宿主统一安全拉取。

## 安装

### 方式一：通过插件商店安装（推荐）

在 Nuono Dashboard 进入 **插件商店 → 平台适配器**，找到 **OneBot v11** 直接点击安装，等待自动构建并重启即可生效。

### 方式二：从源码仓库手动安装

在 Nuono 主仓库根目录下执行：

```bash
git clone https://github.com/xinxiuzhu/nuono-adapter-onebotv11.git adapters/onebotv11
cargo run
```

## 接入方式

安装并重启 Nuono 后，在 OneBot 客户端中配置反向 WebSocket 地址：

- `ws://<你的主机>:9923/ws`
- 或 `ws://<你的主机>:9923/onebot/v11/ws`

OneBot 客户端直接通过反向 WebSocket 接入，无需在后台手动创建托管实例；后台配置的连接鉴权设置会自动生效。

## 本地开发与测试

独立运行本仓库测试与代码检查：

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

所有测试均使用本地构造的事件与动作样例，无需真实机器人账号。安装到 Nuono 主仓库中统一构建时，Nuono 会自动将 `nuono-*` 依赖重定向到宿主本地 `crates/` 源码。

## 开源协议

本项目基于 [Apache-2.0](LICENSE) 协议开源。
