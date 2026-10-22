# SoloAPI Connect 独立客户端仓库

先读 README.md、GETTING_STARTED.md 和 TEST_PLAN.md。本仓只维护 SoloAPI Connect 桌面客户端，源码直接位于根目录的 src/、src-tauri/，不是 SoloAPI 服务端工程。

## 开发与同步

- 当前基线为 0.1.5。两台电脑都使用本私有仓库；旧 Sub2API 工作区中的客户端目录只作为历史来源，不再作为同步入口。
- 每轮先检查 git status、当前分支和远程地址。保留已有改动；不要强制推送、重置工作区或自动删除未提交文件。
- 功能与测试修复使用 codex/ 前缀分支。同一轮工作在两台电脑上使用同一条分支，换电脑前提交并推送，接手电脑先拉取。用户要求上传或同步时可以推送相应分支；合并到 main 前说明改动和检查结果。
- 按文件选择提交范围。node_modules、target、下载的安装包、test-results、真实配置、密钥、日志、认证文件与数据库不进入 Git。
- UPSTREAM.lock.json 记录引入时的上游基线。docs/upstream/CLAUDE.md 是上游设计约定存档，其中公开仓工作流、外部 design 仓和版本规则不代表本仓已经配置了这些设施。原上游工作流文件为保持源码和历史测试完整而保留；本私有仓库 GitHub Actions 已禁用。启用前需逐项改为本项目的行为，不能直接运行原上游发布/部署流程。

## 产品与实现

- 提供 GPT/Codex、Claude Desktop、Claude Code、WorkBuddy 和官方 DeepSeek Harness 桌面版的模型接入（2026-10-22 用户扩展范围）。不内置 AI，后两者按真实进程定位配置。两个 Claude 入口配置独立，同组密钥复用。不要恢复 MCP、Skills、生图、用量工作台、云同步等产品入口。
- 优先复用 LoongPort/CC Switch 实现；上游文件保持最小改动，专用逻辑集中在 src/components/soloapi/ 与 src-tauri/src/soloapi/ 等目录。
- 保留 MIT、上游署名及 README_UPSTREAM.md。不要复制 Sub2API 服务端实现到客户端。
- 不改动 npm 包名或 Rust crate 名来做表面品牌替换；它们存在内部引用。面向用户的名称已经由 Tauri 配置确定。
- remote-config/ 和 crowd-metrics/ 是继承的 pnpm workspace 包，为保持锁文件和测试依赖一致而保留；不要擅自部署它们。

## 测试边界

- 用户要求在备用机测试时，可在该测试任务范围内安装依赖、安装/卸载助手与官方客户端、创建独立测试数据、复现问题和修改客户端源码。主电脑不因本仓存在而被视为可清理的测试机。
- 不连接或更改生产服务器、开启维护、修改站点设置、使用 SSH、购买服务或发布生产安装包。真实账号由用户在软件中登录，不向聊天或报告提供凭据。
- 修改客户端配置前保存可恢复备份。仅清理已经确认属于本次测试的目录和进程；不要批量结束进程，不终止承载当前会话的 Codex。
- 真正的运行时定位与 Release 门禁验收不得设置 CC_SWITCH_TEST_HOME，不用 Debug 豁免或假进程结果替代真实客户端验证。
- 执行 scripts/run-regression.ps1 中与修改相关的检查。仅文档或打包目录变化可验证路径、语法与源码一致性；应用行为修改需执行对应前端/原生测试，发安装包前构建 Release。
- 所有新电脑测试从 NOT_RUN 开始。自动化测试、假进程、配置回读、助手 API 测试、真实客户端首条回复分别记录。没有真实首条回复就写未验证。
- 测试产物保存在被忽略的 test-results/；要提交报告时先脱敏并另存 docs/test-reports/。修复后使用新的测试版本和独立安装包，保留原始 0.1.5 基线。
