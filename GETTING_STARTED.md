# 两台 Windows 电脑同步与测试

**2026-11-02 更新功能候选：**先读 [HANDOFF.md](HANDOFF.md) 顶部。只测试升级时可直接下载官网的 [0.2.4-rc.1 基础版](https://susuantoken.com/downloads/connect/releases/0.2.4-rc.1/SusuanToken-0.2.4-rc.1-windows-x64-setup.exe)，覆盖安装后从软件内更新到 0.2.4-rc.2，无需为下载配置 GitHub。源码接手使用 `codex/in-app-updates-20261102`；更新签名、发布机和测试机构建区别见 [APP-UPDATES.md](docs/APP-UPDATES.md)。下方 0.2.3 下载说明保留为历史候选操作。

当前私有仓库：https://github.com/ChengFlow798/soloapi-connect

2026-10-29 已完成仓库转移，GitHub owner 已核实为 ChengFlow798，源码历史和测试附件保留。此前仓库属于 icejyzy0430，ChengFlow798 未获授权时访问私有仓库会返回 404。两台电脑后续使用当前地址与 ChengFlow798 账号；已有源码只需更新本仓 origin，无需删除重建。

本仓源码直接位于根目录，克隆后即可开发，不再需要从 Sub2API 仓库提取补丁。基线是 SoloAPI Connect 0.1.5。原电脑已有验证范围和未测项目见 [docs/BASELINE.md](docs/BASELINE.md)。

**当前测试候选是速算通 0.2.3-rc.1。** 请使用上面的新地址、`codex/release-single-account-20261029` 分支和 [v0.2.3-rc.1 预发布](https://github.com/ChengFlow798/soloapi-connect/releases/tag/v0.2.3-rc.1)。`main`、旧版本标签及网站的正式下载不是本轮候选入口。

两台 agent 每次接手先读 [HANDOFF.md](HANDOFF.md)，按其中固定的源码提交与安装包测试，再把报告和修复提交回测试分支。GitHub 暂时无法访问时，可通过该文档中的 Git bundle 流程离线交接。

## 备用机第一次下载

安装 [Git for Windows](https://git-scm.com/downloads/win) 和 [GitHub CLI](https://cli.github.com/)，重新打开 PowerShell。使用用户指定的 ChengFlow798 账号登录：

```powershell
gh auth login --hostname github.com --git-protocol https --web
gh auth setup-git
```

私有仓库访问 404 时，先在备用机 agent 实际使用的终端执行 `gh api user --jq .login` 和 `gh repo view ChengFlow798/soloapi-connect --json url,viewerPermission`。Codex/ChatGPT 登录、浏览器 GitHub 登录和终端 Git 认证是不同入口；普通网页抓取不能代替已授权的 GitHub CLI。不要发送密码或 token，具体排查见 HANDOFF.md。

在准备存放项目的目录运行下面命令；目标 SoloAPI-Connect 文件夹应尚不存在：

```powershell
git clone --branch codex/release-single-account-20261029 https://github.com/ChengFlow798/soloapi-connect.git SoloAPI-Connect
Set-Location .\SoloAPI-Connect
git status
```

两台电脑的磁盘和文件夹路径可以不同。克隆会自动绑定 origin，不需要再次 git init 或手动添加远程。登录采用浏览器授权，不把 token 放进仓库链接或聊天。[GitHub 认证说明](https://docs.github.com/en/get-started/git-basics/caching-your-github-credentials-in-git)

## 先测试已有安装包

只运行已有安装包不需要 Node、Rust 或 Visual Studio。下载私有仓库里的 0.2.3-rc.1 候选：

```powershell
gh release download v0.2.3-rc.1 --repo ChengFlow798/soloapi-connect --pattern "SusuanToken-0.2.3-rc.1-windows-x64-setup.exe" --pattern SHA256SUMS.txt --dir downloads\0.2.3-rc.1
Get-FileHash .\downloads\0.2.3-rc.1\SusuanToken-0.2.3-rc.1-windows-x64-setup.exe -Algorithm SHA256
Get-Content .\downloads\0.2.3-rc.1\SHA256SUMS.txt
```

安装包 SHA256 应为 `3cde570d3ba93144e35494c0bff4ea987fec61eda5a28792beafad0f14c0e4bf`。核对后再运行候选安装包。该包尚未签名，缺少 WebView2 时安装过程需要联网。不要关闭系统安全防护来绕过检查。

在备用机的 Codex 中打开这个仓库目录，将 [CODEX_TASK.md](CODEX_TASK.md) 的内容作为任务发送。测试清单在 [TEST_PLAN.md](TEST_PLAN.md)，报告模板在 [REPORT_TEMPLATE.md](REPORT_TEMPLATE.md)。登录由你在软件里完成。

已克隆原仓库时，先保存现有工作并检查 `git status`，再获取测试分支：

```powershell
git fetch origin
git switch codex/release-single-account-20261029
git pull --ff-only
```

Git 首次切换时会跟踪同名远程分支。切换遇到未提交修改或分叉时保留现场，不用强制重置。`git pull` 更新源码，安装包仍需从上面的指定预发布标签下载。本轮五客户端模型同步验收见 [RELEASE-TEST-0.2.3.md](docs/RELEASE-TEST-0.2.3.md)。

## 修改源码和重新构建

已验证组合：Node 24、pnpm 10.12.3、Rust 1.95、MSVC 2022 和 Windows SDK。Rust 版本由 rust-toolchain.toml 固定。Windows 原生构建需要 Visual Studio Build Tools 的“使用 C++ 的桌面开发”组件与 WebView2；可让备用机上的助手按 [Tauri 官方准备说明](https://v2.tauri.app/start/prerequisites/) 检查和补齐。

构建工具准备后，在仓库根目录执行：

```powershell
npx.cmd --yes pnpm@10.12.3 install --frozen-lockfile
npm.cmd run tauri -- dev
```

上面启动开发窗口。真正的进程退出门禁与真实客户端接入应另用 Release 安装包验收。构建安装包（包括相关源码回归）：

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-windows.ps1
```

产物在 src-tauri/target/release/bundle/nsis/。ExecutionPolicy Bypass 仅作用于这一次 PowerShell 进程，不永久修改系统策略。

可独立运行的检查：

```powershell
# 基础环境信息，不读取认证文件内容
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\collect-environment.ps1
# 受控假进程，不调用模型、不修改真实客户端配置
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\run-regression.ps1 -Stage ProcessReaders
# 已准备编译工具后执行源码回归
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\run-regression.ps1 -Stage Source -InstallDependencies
```

## 日常同步

从旧账号仓库克隆过的电脑，先检查 git status 并保留本地工作，再更新本仓的 origin（不重新初始化、不删除目录）：

```powershell
git remote set-url origin https://github.com/ChengFlow798/soloapi-connect.git
git remote -v
```

若 GitHub CLI 已保存多个账号，使用 `gh auth switch --hostname github.com --user ChengFlow798` 选择本项目账号，再运行 `gh api user --jq .login` 核实。浏览器也在同一个账号下访问新地址。

只接收 main 更新且本地没有修改时：

```powershell
git switch main
git pull --ff-only
```

换电脑前，先在正在开发的电脑提交和推送。建议每项修复使用一条 codex/ 分支：

```powershell
git switch -c codex/test-pc-fixes
git status --short
git add -- "本次修改的文件路径"
git diff --cached --stat
git commit -m "fix: describe the client test fix"
git push -u origin codex/test-pc-fixes
```

上面的文件路径是占位符，替换为实际文件；不要把整个用户目录或测试账号数据提交。另一台电脑接手这条分支：

```powershell
git fetch origin
# 第一次接手此分支
git switch --track origin/codex/test-pc-fixes
# 已有本地同名分支时改用 git switch codex/test-pc-fixes
git pull --ff-only
```

若需要用另一台电脑上尚未合入 main 的代码测试，必须切换到那条分支。完成验证后再合并到 main。切换或拉取遇到未提交修改/分叉时先处理，不用 reset --hard、clean -fd 或 force push 清除工作。git pull 只更新代码；依赖变化后重新安装，安装包需要重新构建或下载新的测试附件。

本仓不会同步系统安装的软件、个人配置、登录状态、密钥或聊天历史。
