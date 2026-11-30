# 备用机接手任务

**【2026-11-30 最新任务：测试新公开仓库轻量免安装版 `v1.0.1-rc.1`】**

客户端主线已切换至单文件免安装新公开仓库 https://github.com/ChengFlow798/susuantoken-connect-lite （主打 Codex，辅助支持 Claude Code / Claude 桌面版）。请不要再安装或复测下方旧版 0.2.x 安装器，直接执行：

```powershell
git clone https://github.com/ChengFlow798/susuantoken-connect-lite.git
Set-Location .\susuantoken-connect-lite
Get-Content .\HANDOFF.md -Encoding utf8
```

阅读新仓 `HANDOFF.md` 后直接按其中的「第 1 步 → 第 5 步」完整执行 `v1.0.1-rc.1`（`SusuanToken-Connect.exe`，`1,435,136` 字节，SHA256 `667cfadaaf0cf469e3ab1a495f4b8db927f777b59f8e0e59b560b356e87e9c6c`）实机验收；**切勿关闭承载当前会话的宿主 Codex**；测试完成后回到本旧仓（`ChengFlow798/soloapi-connect`）基于 `codex/online-catalog-20261102` 新建 `codex/test-pc-lite-20261130` 分支回传**严格脱敏**（两仓均为 Public 公开仓）的测试报告并更新本仓 `HANDOFF.md` 顶部。

---

（以下为 0.2.x 历史接手记录存档）

本轮历史任务：切换到 `codex/in-app-updates-20261102`，先按 HANDOFF.md 顶部与 docs/APP-UPDATES.md 验收软件内更新。普通 Windows 桌面覆盖安装一次 0.2.4-rc.1 基础版，再在助手里测试“暂不更新 → 重开再次提醒 → 立即更新到 0.2.4-rc.2”。升级前后核对账号、接入记录、备份和目标客户端配置；不要终止承载当前对话的 Codex。测试完成将脱敏结果提交到独立测试分支回传。以下保留上一轮接入任务供补测。

本项目当前仓库为 https://github.com/ChengFlow798/soloapi-connect，使用用户指定的 ChengFlow798 账号访问。2026-10-29 已完成仓库转移并核验 owner、私有状态与测试附件。若从旧账号地址克隆，保留本地工作并更新本仓 origin；不要要求用户改登录 icejyzy0430。

请在这台备用 Windows 电脑上测试本仓的速算通 / SoloAPI Connect 0.2.3-rc.1 候选。先读 AGENTS.md、HANDOFF.md、GETTING_STARTED.md、docs/RELEASE-TEST-0.2.3.md 和 docs/test-reports/2026-10-29-single-account-0.2.3.md。TEST_PLAN.md 和 docs/BASELINE.md 供历史范围对照。

检查 git status、当前分支、远程地址与工具环境，保留已有修改。源码位于仓库根目录，不需要寻找 Sub2API 工程或旧电脑的目录。

源码使用 `codex/release-single-account-20261029` 分支，安装包使用 `v0.2.3-rc.1` 预发布附件 `SusuanToken-0.2.3-rc.1-windows-x64-setup.exe`，SHA256 为 `3cde570d3ba93144e35494c0bff4ea987fec61eda5a28792beafad0f14c0e4bf`。先下载并核验本候选，记录本机基线，再逐项实测；不要下载旧候选替代。

可安装所需测试依赖与官方客户端、安装/卸载本助手、创建独立测试数据、复现问题、修复客户端代码并重新构建。修改已有配置前备份；不要连接或改动生产服务器，不操作承载当前会话的 Codex 进程。真实账号登录由我在软件中完成。

主电脑可能仍在开发，请从接到的交接版本创建独立 codex/test-pc-* 分支；修复后执行对应回归与实际复测。完成后将本次客户端源码修改、必要的脱敏报告提交并推送到本私有仓库的工作分支，告知分支名、提交号、报告路径和实际测试包哈希供主电脑拉取；离线则按 HANDOFF.md 导出回传 bundle。只有报告变化也可以提交，不创建空提交；不要强制推送或自动发布生产版本。

用 REPORT_TEMPLATE.md 记录结果。分别验收 Codex、Claude Code、Claude Desktop、WorkBuddy、官方 DSH 的真实自动定位、Release 退出门禁、模型菜单、首条回复、文件工具调用和恢复。Claude Code 完整菜单需要 2.1.242 或更新版本；WorkBuddy 导入完整列表后由用户自行选模型；DSH 检查完整列表与新会话默认模型。GPT 使用企业 Pro 分组；用户已允许两个 Claude 选择账号中可用的 Claude 分组。具体按 docs/RELEASE-TEST-0.2.3.md 处理，记录实际分组，不掩盖线路或客户端限制。

没有验证的项目明确写 NOT_RUN 或 BLOCKED。原电脑的单元测试、模拟原生接口的无界面浏览器结果和只读进程/目录检查，不能当作备用机真实客户端验收通过。
