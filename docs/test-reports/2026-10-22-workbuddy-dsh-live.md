# WorkBuddy / 官方 DSH 安装包与真实调用验收

日期：2026-10-22。本轮由用户授权安装包、两个真实客户端的首条回复和工具调用测试，测试后恢复配置。官网暂不修改。

## 环境与隔离

- SoloAPI Connect 使用实际 NSIS 安装包，独立安装目录及产品支持的数据目录设置；未设置 `CC_SWITCH_TEST_HOME`，未用 Debug 豁免。
- WorkBuddy 5.8.3 与官方 DSH 0.2.1-rc.2 使用独立配置目录。原有用户模型配置先记录哈希，所有备份和凭据仅存于 Git 忽略的本机测试目录。
- 用户已在助手登录。验收通过本机 WebView / Electron 后台连接操作实际安装程序和客户端页面，避免移动用户鼠标键盘。没有把直接 HTTP 模型探测作为客户端回复证据。
- 工具测试限定为专用工作区内的合成验收文件，不使用用户项目作为测试输入。

## 安装后发现的缺陷与修复

1. 0.1.6 安装成功、真实页面可打开，但继承 PowerShell 7 的模块路径时，Windows PowerShell 5.1 的签名检查会加载不兼容的 Security 模块。0.1.7 仅清理检测子进程的 `PSModulePath`，让它使用对应版本的标准模块，不修改用户的系统环境。
2. WorkBuddy 某些后台子进程的环境不适合作为配置目录证据。0.1.7 从桌面主进程读取路径；已核实的同程序子进程仍计入退出门禁，但不再读取它们的环境寻找目录。

修复后 46 项原生专项通过，1 项配置导出夹具默认忽略；原有 Codex / Claude 进程读取回归通过。真实 WorkBuddy 修复后扫描返回 1 个实际配置目录，7 个运行进程仍被统计。

## 实测记录

| 项目 | 状态 | 说明 |
|---|---|---|
| 0.1.6 NSIS 安装及启动 | PASS | 静默安装返回 0，实际安装的程序显示五入口页面 |
| 官方 DSH 临时安装 | PASS | 官方签名安装器返回 0，签名桌面主程序及 desktop 后台正常启动 |
| 0.1.7 修复版安装与启动 | PASS | NSIS 更新安装返回 0；实际安装版本为 0.1.7；登录状态及 11 个分组保留 |
| 实际目录与退出门禁 | PASS | 两种软件均定位到本次实际运行目录；运行中原生写入调用被拒绝，文件哈希不变 |
| 真实界面一键接入 | PASS | 在安装后的助手中选择大类、小分组、模型，点击接入；实际客户端加载成功 |
| WorkBuddy 首条回复与工具 | PASS（选定组合） | GPT / Claude 均真实完成；GPT 首次 502，重试成功，见下表 |
| DSH 首条回复与工具 | PASS（选定组合） | Claude 与保底官 Key 的 GPT 6.1 完整通过；其他 GPT 组合有失败记录 |
| 原生恢复 | PASS | 两个客户端均通过助手的恢复按钮操作；3 个目标文件的字节哈希和存在状态与首次接入前一致 |
| 原有用户数据 | PASS | 原 WorkBuddy 模型文件、DSH 凭据和 web profile 均未变化；未生成原 home 的 desktop patch；助手目录设置、窗口设置已恢复，旧 WebView 缓存未变化 |
| 临时安装卸载 | PASS | Connect / 官方 DSH 卸载器均返回 0，确认可执行文件及本次安装注册项已移除；原 WorkBuddy 安装保留 |

## 真实调用矩阵

| 软件 | 模型 / 小分组 | 实际协议 | 首条回复 | 文件读取 → 写入 → 回读 |
|---|---|---|---|---|
| WorkBuddy | gpt-6-sol / gpt-plus 低价线路 | Chat Completions | PASS，首次 502 后重试通过 | PASS |
| WorkBuddy | claude-sonnet-4-6 / Claude 满血 cc max | Chat Completions | PASS | PASS |
| DSH | claude-sonnet-4-6 / Claude 满血 cc max | Messages | PASS | PASS |
| DSH | gpt-6.1-sol / 保底官 Key 0.35x | Responses | PASS | PASS，测试时关闭自动重试 |
| DSH | gpt-6-sol / gpt-plus 低价线路 | Responses | PASS | FAIL，两次续接返回 `service busy`；新会话可读文件，下一模型步骤仍失败 |
| DSH | gpt-6-sol / gpt-plus 低价线路 | Chat（隔离诊断配置） | 未单独测 | FAIL，出现自动重试，主动停止；不能据此把问题只归因于 Responses |
| DSH | gpt-6-sol / codex 官 Key 0.28 | Responses | FAIL，503 `Service temporarily unavailable` | 未继续 |

四个成功组合均由实际客户端发送消息、执行文件工具；核对了真实落盘 JSON 中的唯一 nonce 和 `sum=42`。DSH 的 GPT 6.1 是独立的两轮、六步对话，包含读取、写入和回读，并非助手自身的 API 测试。

本轮共提交 15 条用户测试消息；客户端还可能自动重试和生成标题，因此这个数字不是计费请求次数。未统计费用，不把分组名称或模型目录中的存在当作实时可用性保证。

## 尚未解决与发布边界

- 所测 `gpt-6-sol` 组合存在网关/服务错误和多步续接失败，原因尚未定位到具体服务端环节；后续应带时间、模型、小分组及脱敏请求标识核查。未使用 SSH、修改生产路由或部署服务器。
- WorkBuddy 会把本站一次 Cloudflare 502 显示为 quota / 请求频繁，本轮按原始 HTTP 错误记录，不当作余额不足结论。
- WorkBuddy 初次导入模型后仍需在其模型选择器里选一次；DSH 可自动设置新会话默认模型。
- 这是一台已有客户端/账号环境的 Windows x64 验收，不能代替所有电脑、全部分组、全部模型或长期稳定性测试。
- 安装包保留为本地未签名测试候选，未推送、未发布。官网与 CCS 入口保持原状，尚不满足“所有分组均无问题”的结论。
- 自动审批拦截了包含递归删除测试目录的清理命令，未给出具体原因。采用保留数据的方式：测试文件、日志及备份留在本机；临时安装已卸载，活动配置已恢复。原先不存在的 `app_paths.json` 改名为不会被读取的 `app_paths.acceptance-backup-20261022.json`，未保留活动目录覆盖。

恢复总记录为 `restoration-final.json`；实际 UI / 调用记录为 `live-results.json` 与各客户端脱敏结果摘要；原始会话截图和日志只在忽略目录保留，不进入 Git。

本机证据目录：`test-results/workbuddy-dsh-acceptance-20261022/`。本文不含 Key、登录令牌或原始凭据文件。
