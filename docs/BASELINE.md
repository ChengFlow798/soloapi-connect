# 0.1.5 基线来源与验证范围

整理日期：2026-10-21（Asia/Shanghai）。

本仓从已导出的 SoloAPI Connect 0.1.5 客户端基线整理。导入前逐个核对 1,378 个文件 SHA256，当前开发源码、导出清单完全一致，没有额外未导出的源码。上游是 LoongPort v6.26.2，提交号见根目录 UPSTREAM.lock.json。

客户端应用源码和依赖锁文件保持不变；补充了独立仓库说明与测试脚本路径，并将 .node-version 对齐已验证的 Node 24.18.0。未导入 .superpowers 本地计划目录（11 个文件）。上游工作流原样保留，以维持历史契约测试引用完整；Dependabot 配置移入 docs/upstream/ 存档，不在本仓安排依赖更新任务；新私有仓库 GitHub Actions 在首次推送前禁用，不会运行上游自动部署/发布流程。原 CLAUDE.md 保存在 docs/upstream/ 中，根目录规则改为本独立项目的实际流程。详细导入记录见 baseline-0.1.5/import.json，原始哈希清单见 baseline-0.1.5/source-files.sha256.json。

remote-config/ 和 crowd-metrics/ 是继承的 pnpm workspace 包，保留是为了兼容既有依赖锁文件；本仓不部署它们。没有复制 Sub2API 服务端工程、生产运维材料、个人客户端配置或登录会话。

## 历史测试结论

原电脑的 0.1.5 记录包含 29 项原生回归、27 项界面测试和 15 项受控进程读取样本，以及当前主机上的安装、升级、启动、卸载测试。这是历史结果，不代表新电脑已经通过。

干净测试电脑安装、原生界面实际交互、真实账号下 GPT/Codex、Claude Desktop、Claude Code 各自首条回复仍需按 TEST_PLAN.md 验证。配置写入成功或助手 API 返回成功都不能替代这些实测。

## 测试安装包

本私有仓库的 v0.1.5-test.20261021 附件使用已构建的原始 0.1.5 NSIS 包，没有重新编译或修改二进制。

- 文件：SoloAPI-Connect-0.1.5-windows-x64-setup.exe
- 大小：7,638,554 字节
- SHA256：addd21d3a4a2aeaa66ddf3b10112c3c729bd109783d3a71394a3129bd5ae89da
- 签名状态：未签名

本次整理没有操作真实客户端配置或执行真实模型调用。新电脑结果保存在本地 test-results/，提交报告前需要脱敏。
