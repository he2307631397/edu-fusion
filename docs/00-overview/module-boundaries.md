# EduFusion 模块边界

本文档说明当前项目基础结构的 crate 边界。第一期目标是答题卡识别，因此当前结构只建立可编译、可测试、可扩展的基础骨架，不在本阶段实现具体 OMR 算法。

## Workspace

根目录 `Cargo.toml` 使用 Cargo workspace 管理所有 Rust crate。当前成员包括：

- `crates/fusion-core`
- `crates/omr-engine`
- `crates/answer-sheet-engine`
- `crates/exam-runtime`
- `crates/fusion-api`
- `crates/fusion-sdk`

## Crate 职责

| Crate | 当前职责 | 后续扩展方向 |
| --- | --- | --- |
| `fusion-core` | 共享错误、置信度、区域和证据类型 | 增加任务模型、文件引用、坐标转换和审计字段 |
| `omr-engine` | 答题卡 OMR 引擎边界 | 图像预处理、旋转校正、透视变换、ROI 切割、填涂判断 |
| `answer-sheet-engine` | 答题卡模板和聚合边界 | 模板 JSON Schema、题组映射、考生信息区域、识别结果聚合 |
| `exam-runtime` | 考试场景编排入口 | 组合 OMR、OCR、模板、批处理和人工复核状态 |
| `fusion-api` | API 版本和任务状态边界 | HTTP/gRPC 请求响应、错误码、异步任务模型 |
| `fusion-sdk` | SDK 客户端入口 | 封装答题卡识别、任务查询和模板管理调用 |

## 当前不实现 OMR 算法的原因

用户将继续补充两个开源项目的相关文档。具体 OMR 算法、模板格式和图像处理流程应在阅读这些参考资料后再设计，以避免过早绑定错误抽象。

当前 scaffold 的目标是：

1. 让项目具备标准 Rust workspace 结构。
2. 明确 Phase 1 答题卡识别相关模块边界。
3. 保证所有 crate 可编译并有 smoke tests。
4. 为下一步 OMR 引擎详细设计和实现留出清晰位置。

## 下一步建议

补充参考开源项目文档后，优先新增以下设计文档：

1. `docs/omr-engine-design.md`
2. `docs/answer-sheet-template-design.md`
3. `docs/phase1-implementation-plan.md`

随后再进入 OMR MVP 的算法实现阶段。
