# EduFusion 文档索引

本文档是 EduFusion 的文档导航和归档规则。新增文档应优先放到唯一归属位置，再通过链接引用，避免同一设计在多个文件中重复维护。

## 目录结构

```text
docs/
├── 00-overview/        # 项目级定位、路线图、总体架构、模块边界
├── 10-references/      # 外部项目分析、技术调研、参考资料
├── 20-modules/         # 与 crates 一一对应的长期模块设计
├── 30-phases/          # 按阶段组织的交付设计、计划和验收材料
├── 40-services/        # 与 services 一一对应的服务部署设计
├── 90-archive/         # 过期、废弃或历史版本文档
└── superpowers/        # 研发过程计划和技能工作流产物
```

## 当前核心文档

### 项目总览

- [项目路线图](00-overview/roadmap.md)
- [架构与设计方案](00-overview/architecture-design.md)
- [模块边界](00-overview/module-boundaries.md)

### 参考资料

- [OMRChecker 项目分析](10-references/omrchecker-analysis.md)
- [franken_ocr 接入分析](10-references/franken-ocr-integration.md)
- [Answer Sheet PDF Samples](answersheet/README.md)

### 阶段设计

- [Phase 1 答题卡识别开发设计方案](30-phases/phase1-answer-sheet-recognition/design.md)
- [Phase 1.5 Real-File OMR Demo](30-phases/phase1-5-real-file-omr-demo/demo.md)
- [Phase 1.6 Real Answer-Sheet Adaptation Design](superpowers/specs/2026-07-25-phase1-6-real-answer-sheet-adaptation-design.md)
- [Phase 1.6 Real Answer-Sheet Adaptation Demo](30-phases/phase1-6-real-answer-sheet-adaptation/demo.md)
- [Phase 1.7 Real Fixture and OpenCV Validation Design](superpowers/specs/2026-07-25-phase1-7-real-fixture-opencv-validation-design.md)
- [Phase 1.7 Real Fixture and OpenCV Validation Demo](30-phases/phase1-7-real-fixture-opencv-validation/demo.md)
- [Phase 1.7 Real Fixture and OpenCV Validation Implementation Plan](superpowers/plans/2026-07-25-phase1-7-real-fixture-opencv-validation.md)
- [Phase 1.8 Template Schema and Tooling Design](superpowers/specs/2026-07-25-phase1-8-template-schema-tooling-design.md)
- [Phase 1.8 Template Schema and Tooling Implementation Plan](superpowers/plans/2026-07-25-phase1-8-template-schema-tooling.md)
- [Phase 1.9 API Integration Shell Design](superpowers/specs/2026-07-25-phase1-9-api-integration-shell-design.md)
- [Phase 1.9 API Integration Shell Implementation Plan](superpowers/plans/2026-07-25-phase1-9-api-integration-shell.md)
- [Phase 1.9 API Integration Shell Phase Summary](30-phases/phase1-9-api-integration-shell/design.md)
- [Phase 2 OCR Runtime Boundary Design](superpowers/specs/2026-07-25-phase2-ocr-runtime-boundary-design.md)
- [Phase 2 OCR Runtime Implementation Plan](superpowers/plans/2026-07-25-phase2-ocr-runtime.md)
- [Phase 2 OCR Runtime Delivery](30-phases/phase2-ocr-runtime/design.md)
- [Phase 2.1 Franken OCR Adapter Design](superpowers/specs/2026-07-26-phase2-1-franken-ocr-adapter-design.md)
- [Phase 2.1 Franken OCR Adapter Implementation Plan](superpowers/plans/2026-07-26-phase2-1-franken-ocr-adapter.md)
- [OCR Model Deployment Configuration Design](superpowers/specs/2026-07-26-ocr-model-deployment-config-design.md)
- [OCR Model Deployment Config Implementation Plan](superpowers/plans/2026-07-26-ocr-model-deployment-config.md)
- [Phase 1.10 HTTP Serviceization Design](superpowers/specs/2026-07-26-phase1-10-http-serviceization-design.md)
- [Phase 1.10 HTTP Serviceization Implementation Plan](superpowers/plans/2026-07-26-phase1-10-http-serviceization.md)
- [Phase 1.11 COS, Configuration, and Docker Deployment Design](superpowers/specs/2026-07-26-phase1-11-cos-config-docker-design.md)
- [Phase 1.11 COS, Configuration, and Docker Deployment Implementation Plan](superpowers/plans/2026-07-26-phase1-11-cos-config-docker.md)
- [Phase 1.12 Batch Region Recognition Design](superpowers/specs/2026-07-26-phase1-12-batch-region-recognition-design.md)
- [Phase 1.12 Batch Region Recognition Implementation Plan](superpowers/plans/2026-07-26-phase1-12-batch-region-recognition.md)
- [Phase 1 Rust Workspace Scaffold Plan](superpowers/plans/2026-07-25-phase1-answer-sheet-scaffold.md)

### 模块设计

- [OCR runtime boundary](20-modules/exam-runtime/ocr-boundary.md)
- [OCR runtime module](20-modules/ocr-runtime/README.md)
- [Answer Sheet Engine](20-modules/answer-sheet-engine/README.md)
- [fusion-api](20-modules/fusion-api/README.md)
- [fusion-sdk](20-modules/fusion-sdk/README.md)

### 服务设计

- [vision-service](40-services/vision-service/README.md)

## 模块文档归属规则

`20-modules/` 与 `crates/` 保持同名映射。`crates/` 只放公共模块和基础功能，不放服务进程入口：

| 代码模块 | 文档目录 | 放置内容 |
| --- | --- | --- |
| `crates/fusion-core` | `20-modules/fusion-core/` | 公共类型、错误模型、证据模型、坐标模型 |
| `crates/omr-engine` | `20-modules/omr-engine/` | OMR 图像处理、定位、阈值、气泡识别 |
| `crates/answer-sheet-engine` | `20-modules/answer-sheet-engine/` | 模板系统、题块展开、答题卡结果聚合 |
| `crates/ocr-runtime` | `20-modules/ocr-runtime/` | OCR DTO、文本区域识别后端接口、确定性测试后端、未来 OCR 适配器边界 |
| `crates/exam-runtime` | `20-modules/exam-runtime/` | 考试任务编排、批处理、复核状态 |
| `crates/fusion-api` | `20-modules/fusion-api/` | HTTP/gRPC/API schema、错误码、任务状态 |
| `crates/fusion-sdk` | `20-modules/fusion-sdk/` | SDK 调用方式、客户端封装 |

## 服务文档归属规则

`40-services/` 与 `services/` 保持同名映射。服务文档描述进程启动、部署配置、路由组装、HTTP handler wiring 和服务本地 transport wrapper。不要把服务文档放入 `20-modules/`。

## 阶段文档归属规则

`30-phases/` 保存阶段性交付材料。阶段文档可以引用模块文档，但不要复制模块设计正文。

推荐结构：

```text
30-phases/<phase-name>/
├── design.md              # 阶段设计方案
├── implementation-plan.md # 实施计划
├── acceptance.md          # 验收标准和测试报告
└── changelog.md           # 阶段内重要设计变更
```

## 避免重复的规则

1. 项目定位、长期路线、开源策略只放 `00-overview/`。
2. 外部项目分析只放 `10-references/`。
3. 长期模块边界和接口设计只放 `20-modules/<module>/`。
4. 某个阶段如何组合多个模块交付，只放 `30-phases/<phase>/`。
5. 如果一个文档需要引用另一个主题，使用相对链接，不复制全文。
6. 废弃文档移动到 `90-archive/`，并在文件开头说明废弃原因和替代文档。
