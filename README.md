# 速算通客户端仓库（已导向新轻量版 + 两机通讯枢纽）

> [!IMPORTANT]
> **【给备用测试机 `pc-a` / 接手 Agent 的最新导向 · 2026-12-01（`v1.0.2-rc.1`）】**
>
> 1. **主线新公开仓库（只读拉取）**：https://github.com/ChengFlow798/susuantoken-connect-lite （Public，无需授权即可拉取与下载）。
> 2. **⚠️ 重要通讯提醒**：测试机账号对新仓 `susuantoken-connect-lite` **没有写权限**——**切勿把反馈只写在新仓本地 `README.md` 而不推送到本旧仓**（否则主电脑看不到）。所有测试报告、回执与问题反馈请一律提交并 `git push` 到**本旧仓 `ChengFlow798/soloapi-connect`** 的 `codex/test-pc-lite-<YYYYMMDD>` 分支！
> 3. **当前最新待测候选（已修复 Codex 推理等级缺失与两项 P2）**：[`v1.0.2-rc.1` · `SusuanToken-Connect.exe`](https://github.com/ChengFlow798/susuantoken-connect-lite/releases/tag/v1.0.2-rc.1)
>    - 候选源码提交：`56e6d4eb40b8c89cc1b99be2e98a39e244419ade`
>    - 文件大小：`1,451,520` 字节（未做 Windows Authenticode 代码签名）
>    - **SHA256**：`958cc72ab39e5b54bc2e81e966fbd58b5c6b8c983d80060dbcaffd92d4051b57`
>    - **测试机完整分步复测手册（读完直接执行）**：新仓 [`HANDOFF.md`](https://github.com/ChengFlow798/susuantoken-connect-lite/blob/main/HANDOFF.md)
> 4. **测试机快速更新与阅读命令**（若新仓本地有未提交笔记，先另存保留再读取远端 `HANDOFF.md`）：
>    ```powershell
>    Set-Location .\susuantoken-connect-lite
>    git fetch origin
>    git show origin/main:HANDOFF.md
>    ```
> 5. **⚠️ 宿主安全与公开仓脱敏提醒**：
>    - 新工具在确认配置运行中的软件时会执行 `taskkill` 关闭 `ChatGPT.exe` / `Codex.exe`：**切勿对承载当前 agent 会话的宿主 Codex 点击「关闭并继续」**；请从宿主外普通桌面运行并先做文件备份。
>    - **回传方式**：若测试机仅对本旧仓有推送权限，请在本旧仓基于 `codex/online-catalog-20261102` 分支新建 `codex/test-pc-lite-<YYYYMMDD>` 分支提交脱敏报告（`docs/test-reports/`）并更新本仓 [`HANDOFF.md`](HANDOFF.md) 顶部后推送；主电脑会从本仓拉取审阅并同步至新仓。
>    - **当前新旧两个仓库均为 Public 公开仓库**，提交前必须彻底脱敏（严禁出现真实账号/邮箱、API Key、JWT、完整配置文件、隐私路径或任何凭据）。

---

## 历史基线归档：速算通 0.2.5（Windows 在线目录候选）

本轮 `0.2.5-rc.1` 修复 Claude 分类筛选，接入服务端在线目录。开发分支为 `codex/online-catalog-20261102`，安装包与新电脑验收先看 [当前交接](HANDOFF.md) 和 [本轮说明](docs/RELEASE-TEST-0.2.5.md)。官网测试更新通道已发布本版，旧基础版可在软件内检查更新；后台候选已暂存但尚未激活，完整在线目录验收等待后台上线。

本仓为速算通（原 SoloAPI Connect）独立私有客户端仓库，用于主电脑开发、备用机测试与代码同步。

更新功能见 [软件内更新](docs/APP-UPDATES.md)：0.2.4-rc.1 基础版启用启动检查和右上角更新入口，0.2.4-rc.2 用于验证真实下载、验签、安装与重开。旧版需要先覆盖安装一次基础版；以后从软件内更新。源码在 `codex/in-app-updates-20261102`，测试通道独立于网站现有默认下载。

前一候选 [0.2.3-rc.1](https://github.com/ChengFlow798/soloapi-connect/releases/tag/v0.2.3-rc.1) 已整合备用机 `08cbae6` 的报告和登录提示修复，新增单账号登录、更换/退出、旧多账号收敛、Claude 协议权限过滤及检测错误恢复。使用 [HANDOFF.md](HANDOFF.md) 接手，[接入验收清单](docs/RELEASE-TEST-0.2.3.md) 中尚未完成的实机门槛继续适用。WorkBuddy 5.9.x 尚未适配；本版并未获得五客户端完整实机通过结论。

历史 0.2.1 使用 [`codex/launch-model-sync-20261028` 测试分支](https://github.com/ChengFlow798/soloapi-connect/tree/codex/launch-model-sync-20261028)和 [0.2.1 预发布附件](https://github.com/ChengFlow798/soloapi-connect/releases/tag/v0.2.1-test.20261028)。2026-10-29 已按用户指定完成向 ChengFlow798 的仓库转移，保持私有，提交历史与测试附件已核验保留。当前候选未合入 main，也没有替换网站正式下载。

0.2.1 补齐五种客户端的模型目录同步与语义回读：Codex 固定写入当前分组目录，Claude Code 写入完整模型菜单，Claude Desktop 导入其直连模式接受的全部 Claude 模型并把所选模型排在默认位置，DSH 导入完整文本目录并按协议拆分混合列表，WorkBuddy 保持完整导入和自主选择。写入前再次核对当前授权；空目录、重复模型、错误指针或模型被撤销时停止，不把文件保存成功等同于真实回复成功。

旧版记录显示“模型列表待同步”，不会在后台改写文件或申请密钥。首页入口可重新同步模型；模型目录更新后必须完全退出并重开客户端。Claude Code 完整菜单最低版本为 2.1.242，版本过旧或无法核实时提供官方更新入口并保留原配置。本候选的真实客户端验收与正式发布状态以本轮报告为准，不能沿用下方历史版本的通过结论。

0.2.0 已随新站 [susuantoken.com](https://susuantoken.com/connect) 发布：助手更名为速算通，使用新站登录和充值入口，新旧域名同一账号合并展示，保留既有 Key 与模型 API 配置身份。用户登录后已完成真实余额、充值页、热唤起、冷启动和刷新不改 Key 验证；见 [0.2.0 迁移准备验收报告](docs/test-reports/2026-10-23-susuan-0.2.0.md)。

[下载 Windows x64 安装包](https://susuantoken.com/downloads/SusuanToken-0.2.0-windows-x64-setup.exe)。这是未签名测试版；安装包校验值见报告。保留 `cc.soloapi.connect` 内部身份、`SoloAPIConnect.exe` 文件名和 `soloapi://` 协议，已有数据与链接继续兼容。

- **两台 agent 的当前交接入口：** [HANDOFF.md](HANDOFF.md)（候选版本、待测项目、报告回传与离线交接）
- **备用机下载、更新、测试和构建：** [GETTING_STARTED.md](GETTING_STARTED.md)
- **给备用机助手的接手任务：** [CODEX_TASK.md](CODEX_TASK.md)
- **测试清单与报告：** [TEST_PLAN.md](TEST_PLAN.md)、[REPORT_TEMPLATE.md](REPORT_TEMPLATE.md)
- **基线来源与未测范围：** [docs/BASELINE.md](docs/BASELINE.md)

源码直接位于本仓根目录的 `src/`、`src-tauri/`，不需要原 Sub2API 工作区。0.1.5 基线包在本私有仓库的 [历史测试附件](https://github.com/ChengFlow798/soloapi-connect/releases/tag/v0.1.5-test.20261021) 中；本轮 0.1.7 候选包保存在本机 `test-results/workbuddy-dsh-acceptance-20261022/package/`，尚未上传发布。

当前 0.1.9 测试包位于本机 `test-results/onboarding-019-package/`。首页持久状态、企业 Pro 分组在 WorkBuddy / DSH 的真实回复与工具调用、安装升级和恢复记录见 [0.1.9 验收报告](docs/test-reports/2026-10-23-onboarding-0.1.9.md)。

SoloAPI 专用模型接入助手，Windows x64 测试版。提供 GPT / Codex、Claude Desktop、Claude Code、WorkBuddy 和官方 DeepSeek Harness 桌面版的模型接入；保留 macOS 平台代码，尚未提供经过实机验收的 macOS 安装包。

## 新手流程

0.1.9 首页面向已配置的软件：显示账号、分组、模型与只读核验状态，主按钮直接打开软件。只有新增、更换或恢复时进入配置流程。运行状态与配置状态分开显示，状态不明时保留现有文件，不自动覆盖。此版修复实装发现的 Windows 普通路径与规范化路径误判，并过滤已知非聊天模型目录。

1. 选择要接入的软件，助手检查安装情况，未安装时提供官方入口。
2. 点击“打开所选软件并自动识别”，助手只读定位实际运行环境。用户无需查找配置、选择文件夹或填写路径。
3. 识别完成后保存工作并完全退出相关客户端；助手记住本次位置，自动复核权限与目录。配置前还会再次检查后台进程。
4. 登录官网注册充值的同一账号，选择大类、小分组；只为选定分组申请或复用 Key，并读取其实际模型目录。登录/刷新不批量创建 Key，也不因分组暂时不可见删除 Key。
5. Codex、Claude Code、Claude Desktop、DSH 可选择模型；WorkBuddy 导入所选分组完整文本模型列表，用户进入软件自行选择。点击「配置并打开」，助手备份、写入并回读，再返回首页。

## 客户端的自动定位

- Codex：只读检查 OpenAI 桌面版直接启动的 app-server，从实际进程 CODEX_HOME 或进程用户令牌的默认目录定位；终端、脚本和其他工具启动的独立引擎不直接作为桌面证据。
- Claude Code：区分 Anthropic 原生版和 npm 的 cli.js，读取实际进程的 CLAUDE_CONFIG_DIR 或 USERPROFILE。写入全局 settings.json，桌面版进程、无关 Node 进程和宿主管理的 Code 会话不会混用。显式 --settings 等启动覆盖会暂停自动采用，提示通过助手打开标准客户端。
- Claude Desktop：检查真实桌面主进程，排除渲染器与 Claude Code，按该进程 LOCALAPPDATA 定位 Claude / Claude-3p 与 configLibrary；LOCALAPPDATA 缺失时使用该进程 APPDATA。普通配置与网关配置作为一对位置记住。桌面网关不使用 Code 的 CLAUDE_CONFIG_DIR。管理员统一连接策略或专用测试数据环境会停止自动覆盖并给出支持提示。

运行时自动定位优先适配 Windows x64。多份环境、权限不足、未知结构、WSL 或远程目录不会按文件修改时间猜测；程序提供下一步提示，手动定位放在高级排查入口。首次尚无配置时，定位本身不创建目录，实际导入才按需创建。Windows 进程参数结构可能随系统更新变化，读取失败时停止自动采用，不请求管理员权限。

确认、备份、导入、恢复和回读绑定同一位置；不同目录的备份分开保存。目录联接目标或环境设置变化会使旧确认失效。单个配置文件为符号链接时停止替换。扫描不输出完整环境变量、命令行、密码或 API Key，不读取用户配置内容来猜测路径。

所有 Claude 分组按协议同时提供给 Desktop 与 Code，同组密钥复用、两端配置独立。只保留模型接入、账户分组、诊断和恢复；无生图、MCP、Skills、用量看板、云同步或高级工作台入口。旧代理记录若没有目录归属，需先在原工具关闭接管并恢复。

## 验收与来源

测试包尚未签名。历史验证范围见 [docs/BASELINE.md](docs/BASELINE.md)。WorkBuddy 与 DSH 的选定 GPT / Claude 组合已完成真实首条回复、文件工具调用和恢复，但部分 GPT 分组组合仍有 502/503 或续接失败，见 [真实调用报告](docs/test-reports/2026-10-22-workbuddy-dsh-live.md)。其他三种客户端的完整闭环、干净新电脑与所有分组覆盖仍需验收。

基于 LoongPort v6.26.2 / CC Switch 接入实现，保留 MIT 许可及 README_UPSTREAM.md。构建套件使用 Node 24、pnpm 10.12.3、Rust 1.95、MSVC 2022 和 Windows SDK。

路径依据：[Claude Code 设置](https://code.claude.com/docs/en/settings)、[环境变量](https://code.claude.com/docs/en/env-vars)、[Claude Desktop 官方配置位置](https://claude.com/docs/third-party/claude-desktop/configuration)、[Codex 配置位置](https://learn.chatgpt.com/docs/config-file/config-advanced#config-and-state-locations)。

新站与控制台：https://susuantoken.com；接入指南：https://susuantoken.com/connect。原站及原模型 API 地址继续兼容；本轮不迁移模型流量或数据库。

## WorkBuddy 与官方 DSH 桌面版（0.1.6）

不内置 AI。先启动目标软件取得实际运行目录，完全退出后再确认位置、备份并写入。Windows x64 当前接受 WorkBuddy 5.8.x、官方 DSH 0.2.1 系列，其他版本停止自动写入并提示适配。

- WorkBuddy：读取主进程 WORKBUDDY_CONFIG_DIR / CODEBUDDY_CONFIG_DIR，验证腾讯签名；合并 models.json 的数组或对象结构，导入所选组完整文本模型目录，保留其他供应商。切换分组只清理本版标记的旧托管条目；外站同名模型会停止导入，不覆盖。接口地址和 Key 自动填写；用户进入 WorkBuddy 自行选模型，首页显示「模型已添加」，不声称已自动选中默认模型。
- 官方 DSH：验证 DeepSeek 签名，并核对主进程、后台子进程的 DSH_HOME 和 desktop 工作目录；不使用渲染器或 web profile 猜路径。分别备份 cordis.patch.yml 与 .credentials.yaml，写入供应商、密钥引用和新会话默认模型。复杂动态 YAML、重复覆盖和未知凭据版本停止写入。
- 两者均保留按实际路径隔离的加密首次备份、恢复前快照、并发修改检查和写入回读。恢复前必须完全退出；DSH 运行时可能自动补写配置。DSH 的共享凭据只恢复助手自己的 Key 引用，保留其他后来更新的登录记录。
- 大分类只组织助手中的可用目录，不更改服务端分组平台、计费或权限。混合分组可出现在多个类别，Key 身份不变。

官网联动方案见 [官网联动方案](docs/WEBSITE-INTEGRATION-PLAN.md)。0.2.0 已在新站替换 CCS 入口，下载、登录、准备额度后，在助手内选择软件和分组；旧站尚未切换。

初版验证范围见 [0.1.6 验收报告](docs/test-reports/2026-10-22-workbuddy-dsh.md)。0.1.7 修复了 PowerShell 模块路径继承和 WorkBuddy 后台子进程定位问题，安装包及真实客户端验收见 [0.1.7 真实调用报告](docs/test-reports/2026-10-22-workbuddy-dsh-live.md)。
