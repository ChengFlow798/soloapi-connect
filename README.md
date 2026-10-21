# SoloAPI Connect 0.1.5

本仓为 SoloAPI Connect 独立私有客户端仓库，用于主电脑开发、备用机测试与代码同步。

- **备用机下载、更新、测试和构建：** [GETTING_STARTED.md](GETTING_STARTED.md)
- **给备用机助手的接手任务：** [CODEX_TASK.md](CODEX_TASK.md)
- **测试清单与报告：** [TEST_PLAN.md](TEST_PLAN.md)、[REPORT_TEMPLATE.md](REPORT_TEMPLATE.md)
- **基线来源与未测范围：** [docs/BASELINE.md](docs/BASELINE.md)

源码直接位于本仓根目录的 `src/`、`src-tauri/`，不需要原 Sub2API 工作区。测试安装包在本私有仓库的 [测试附件](https://github.com/icejyzy0430/soloapi-connect/releases/tag/v0.1.5-test.20261021) 中。

SoloAPI 专用模型接入助手，Windows x64 测试版。只提供 GPT / Codex、Claude Desktop 和 Claude Code 的模型接入；保留 macOS 平台代码，尚未提供经过实机验收的 macOS 安装包。

## 新手流程

1. 选择要接入的软件，助手检查安装情况，未安装时提供官方入口。
2. 点击“打开所选软件并自动识别”，助手只读定位实际运行环境。用户无需查找配置、选择文件夹或填写路径。
3. 识别完成后保存工作并完全退出相关客户端；助手记住本次位置，自动复核权限与目录。配置前还会再次检查后台进程。
4. 用户在本站页面自行注册或登录，选择分组和模型；助手备份并导入，随后重新读取检查文件。
5. 打开目标软件、新建对话验证回复。助手 API 测试是可选诊断，不是启动的前提。

## 三种客户端的自动定位

- Codex：只读检查 OpenAI 桌面版直接启动的 app-server，从实际进程 CODEX_HOME 或进程用户令牌的默认目录定位；终端、脚本和其他工具启动的独立引擎不直接作为桌面证据。
- Claude Code：区分 Anthropic 原生版和 npm 的 cli.js，读取实际进程的 CLAUDE_CONFIG_DIR 或 USERPROFILE。写入全局 settings.json，桌面版进程、无关 Node 进程和宿主管理的 Code 会话不会混用。显式 --settings 等启动覆盖会暂停自动采用，提示通过助手打开标准客户端。
- Claude Desktop：检查真实桌面主进程，排除渲染器与 Claude Code，按该进程 LOCALAPPDATA 定位 Claude / Claude-3p 与 configLibrary；LOCALAPPDATA 缺失时使用该进程 APPDATA。普通配置与网关配置作为一对位置记住。桌面网关不使用 Code 的 CLAUDE_CONFIG_DIR。管理员统一连接策略或专用测试数据环境会停止自动覆盖并给出支持提示。

运行时自动定位优先适配 Windows x64。多份环境、权限不足、未知结构、WSL 或远程目录不会按文件修改时间猜测；程序提供下一步提示，手动定位放在高级排查入口。首次尚无配置时，定位本身不创建目录，实际导入才按需创建。Windows 进程参数结构可能随系统更新变化，读取失败时停止自动采用，不请求管理员权限。

确认、备份、导入、恢复和回读绑定同一位置；不同目录的备份分开保存。目录联接目标或环境设置变化会使旧确认失效。单个配置文件为符号链接时停止替换。扫描不输出完整环境变量、命令行、密码或 API Key，不读取用户配置内容来猜测路径。

所有 Claude 分组按协议同时提供给 Desktop 与 Code，同组密钥复用、两端配置独立。只保留模型接入、账户分组、诊断和恢复；无生图、MCP、Skills、用量看板、云同步或高级工作台入口。旧代理记录若没有目录归属，需先在原工具关闭接管并恢复。

## 验收与来源

测试包尚未签名。历史验证范围见 [docs/BASELINE.md](docs/BASELINE.md)；真实账号下三种客户端首条回复和干净测试电脑验收仍需完成。不要把“配置保存成功”当成真实客户端已收到回复。

基于 LoongPort v6.26.2 / CC Switch 接入实现，保留 MIT 许可及 README_UPSTREAM.md。构建套件使用 Node 24、pnpm 10.12.3、Rust 1.95、MSVC 2022 和 Windows SDK。

路径依据：[Claude Code 设置](https://code.claude.com/docs/en/settings)、[环境变量](https://code.claude.com/docs/en/env-vars)、[Claude Desktop 官方配置位置](https://claude.com/docs/third-party/claude-desktop/configuration)、[Codex 配置位置](https://learn.chatgpt.com/docs/config-file/config-advanced#config-and-state-locations)。

本站：https://soloapi.cc；控制台：https://api.soloapi.cc；教程：https://soloapi.cc/docs/。
