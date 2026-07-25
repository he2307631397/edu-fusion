# edu-fusion OCR 接入 franken_ocr 分析

## 项目定位

`franken_ocr` 是一个纯 Rust、CPU 优先、可嵌入的 OCR/文档解析库，同时提供单文件 CLI `focr`。它的核心目标不是做通用 OCR 框架，而是把 Baidu Unlimited-OCR 等特定视觉语言模型转成自定义 `.focrq` 权重格式，并用模型专用 CPU kernel 离线推理。项目明确要求无 Python、无 CUDA、推理时无网络、无通用 ML framework，适合 edu-fusion 在没有 GPU 的后端、CI、桌面或边缘节点上部署 OCR 能力。依据：`COMPREHENSIVE_PLAN_FOR_FRANKEN_OCR.md:33-53`、`README.md:21-22`、`README.md:48-69`、`Cargo.toml:1-23`。

对 edu-fusion 来说，这个库最有价值的定位是：**把文档图片/PDF 转成结构化 Markdown 和可选布局信息的本地 OCR 引擎**。推荐把它作为 OCR 子系统的本地推理后端，而不是让 edu-fusion 自己维护 Python/CUDA OCR 服务。依据：`src/lib.rs:77-90`、`src/lib.rs:335-389`、`src/cli.rs:117-147`。

## 当前能力

### 输入能力

当前项目面向以下输入：

1. PNG/JPG 等普通文档图片。
2. 扫描型 PDF。CLI 会原生识别 PDF，纯 Rust rasterize 每页后走与图片相同的 pipeline。
3. PDF 页码选择，支持 `--pages` 的页码和范围表达式。
4. 宽幅双页扫描的拆页尝试，使用 `--split-spreads`。
5. 多图批处理，使用 `ocr-batch` 一次加载模型后处理多张图片。
6. 多页跨页解析，使用 `--multi-page`，把多页作为一个上下文相关文档解析，输出 `<PAGE>` 分隔的单个 Markdown。
7. in-memory `image::DynamicImage`，适合 edu-fusion 已经完成上传、解码、预处理后直接调用。

依据：`README.md:75-82`、`README.md:85-117`、`src/cli.rs:237-323`、`src/lib.rs:391-423`、`src/lib.rs:592-684`。

### 模型与任务能力

默认模型是 `unlimited-ocr`，用于普通文档 OCR 和 PDF 文档解析。项目还保留 model zoo 路由：GOT-OCR2 用于数学、表格、图表、分子、几何等更结构化的 OCR 模式，SmolVLM2 用于图片描述/VQA，OneChart 用于图表数据，TrOMR 用于乐谱 MusicXML。edu-fusion 的常规 OCR 功能应优先使用默认 `unlimited-ocr`，只有需要特定结构输出时再显式选择专用模型。依据：`README.md:50-68`、`src/lib.rs:363-374`、`src/cli.rs:282-303`、`src/cli.rs:435-465`。

### 运行形态

项目提供两类稳定使用方式：

1. **Rust library**：`OcrEngine` 是同步阻塞 API，内部拥有一个 `asupersync` runtime。模型首次使用时加载并缓存。适合 edu-fusion 的 Rust 后端或 Tauri/native side 直接嵌入。
2. **CLI/robot fallback**：`focr` 和 `franken_ocr` 两个二进制都从同一个 `cli_main()` 入口分发。CLI 适合非 Rust 服务通过子进程调用，robot mode 适合 agent 或自动化系统逐行消费 NDJSON。

依据：`Cargo.toml:9-23`、`src/lib.rs:77-90`、`src/lib.rs:270-283`、`src/cli.rs:38-78`、`src/robot.rs:1-36`。

## 输出形态

### Markdown

最基础输出是 Markdown 字符串。Library 的 `OcrEngine::recognize(&Path) -> FocrResult<String>` 返回 Markdown。CLI `focr ocr page.png` 默认把 Markdown 写到 stdout，也可以用 `-o page.md` 写文件。robot mode 成功时在 `run_complete.markdown` 字段携带同一份识别文本。依据：`src/lib.rs:335-378`、`src/cli.rs:119-126`、`src/cli.rs:1420-1460`、`src/robot.rs:52-66`。

### JSON 布局输出

`focr ocr --json` 或输出路径为 `.json` 时，会输出结构化 JSON。底层结构是 `RecognizedDocument { markdown, layout }`，其中 `layout` 是 `LayoutSpan` 列表，每个 span 有 `label` 和源图像像素坐标 bbox `[x1, y1, x2, y2]`。这对 edu-fusion 做高亮、引用定位、版面还原、段落级检索很关键。依据：`src/native_engine/mod.rs:884-906`、`src/lib.rs:425-480`、`src/cli.rs:1420-1458`。

### Figure/图片区域输出

开启 `--extract-figures` 时，库会返回 `RecognizedDocument` 加 `Vec<ExtractedFigure>`。每个 figure 有 index、label、bbox、Markdown 引用 token 和原分辨率 crop image。CLI 会把这些区域写成图片文件，并重写 Markdown/JSON 中的引用。适合 edu-fusion 在教材、试卷、讲义里保留图表或照片区域。依据：`src/native_engine/mod.rs:908-930`、`src/lib.rs:483-543`、`src/cli.rs:160-170`、`src/cli.rs:1302-1359`。

### Robot NDJSON

robot contract 是 versioned NDJSON，每行一个 JSON object，字段包含 `schema_version`。当前事件集合包括 `run_start`、`stage`、`page`、`staff`、`music_warning`、`run_complete`、`run_error`。OCR 成功结果在 terminal `run_complete.markdown`，失败结果在 `run_error`，其中 `code` 与进程 exit code 保持一致。依据：`src/robot.rs:1-36`、`src/robot.rs:39-81`、`src/robot.rs:83-163`。

### 批处理 JSON

`focr ocr-batch --json` 输出一个 summary JSON，包含 `schema_version`、`command`、`count`、`decode_mode`、`seconds_total`、`seconds_per_image`、`results`。`--multi-page --json` 则输出 `command: batch.multi_page`、`pages`、`seconds`、`decode_mode`、`markdown`。依据：`src/cli.rs:2025-2151`。

### 运行历史与错误码

CLI 会 best-effort 写入本地 run telemetry，后续可通过 `runs` / `sync` 暴露。错误码是稳定公共契约：0 成功，1 泛型或未实现，2 usage，3 model not found，4 input decode，5 timeout，6 cancelled，7 format mismatch。依据：`README.md:63-65`、`src/cli.rs:1241-1285`、`src/error.rs:1-77`、`src/error.rs:116-145`。

## edu-fusion 推荐集成方式

### 推荐优先级

1. **首选：Rust library 嵌入**。如果 edu-fusion 的 OCR 服务层能使用 Rust，直接持有一个长生命周期 `OcrEngine`。这样可以复用模型加载和 decoder cache，避免每次调用拉起进程，也能直接拿到 `RecognizedDocument`、`ExtractedFigure` 和 `DynamicImage` API。
2. **次选：本地 sidecar CLI**。如果 edu-fusion 主体是 Node/Python/Java/Kotlin 等，先把 `focr` 当成本机 sidecar。普通请求使用 `focr ocr --json`，长任务和 agent workflow 使用 `focr robot run` 逐行解析 NDJSON。
3. **避免：每个 OCR 请求新建模型进程或新建多个并发 engine**。项目设计是一个模型实例加载后复用，外层页面顺序处理，kernel 内部吃满核心。并发多 forward 反而可能造成超额内存和线程争用。

依据：`src/lib.rs:77-90`、`src/lib.rs:545-590`、`src/native_engine/mod.rs:201-218`、`.claude/skills/focr/SKILL.md` 的 Library Integration 说明。

### edu-fusion 中的建议模块边界

建议在 edu-fusion 中新增一个 OCR adapter，而不是把 `franken_ocr` 调用散落在业务代码中：

```text
edu-fusion upload/document pipeline
  -> OcrJob { input_uri/path, page_selection, output_mode, task }
  -> FrankenOcrAdapter
       - library mode: OcrEngine singleton
       - cli mode: focr subprocess + JSON/NDJSON parser
  -> OcrArtifact
       - markdown
       - layout spans
       - figures
       - pages / warnings / timings
       - engine provenance and exit code
  -> edu-fusion indexing / course material / QA / preview
```

这样可以把模型路径、下载策略、超时、错误码、重试、输出 schema 统一封装，后续如果 edu-fusion 要切换模型或加远程 OCR fallback，也不会影响业务层。

## API/CLI 示例

### Rust library：Markdown

```rust
use std::path::Path;
use franken_ocr::OcrEngine;

fn main() -> franken_ocr::FocrResult<()> {
    let engine = OcrEngine::new()?;
    let markdown = engine.recognize(Path::new("page.png"))?;
    println!("{markdown}");
    Ok(())
}
```

依据：`src/lib.rs:270-283`、`src/lib.rs:335-378`。

### Rust library：Markdown + bbox layout

```rust
use std::path::Path;
use franken_ocr::OcrEngine;

fn main() -> franken_ocr::FocrResult<()> {
    let engine = OcrEngine::new()?;
    let doc = engine.recognize_with_layout(Path::new("page.png"))?;
    println!("{}", doc.markdown);
    for span in doc.layout {
        println!("{} {:?}", span.label, span.boxes);
    }
    Ok(())
}
```

依据：`src/lib.rs:425-480`、`src/native_engine/mod.rs:884-906`。

### Rust library：批量图片

```rust
use std::path::Path;
use franken_ocr::OcrEngine;

fn main() -> franken_ocr::FocrResult<()> {
    let engine = OcrEngine::new()?;
    let pages: Vec<&Path> = vec![Path::new("p1.png"), Path::new("p2.png")];
    let results = engine.recognize_batch(&pages)?;
    for result in results {
        match result {
            Ok(markdown) => println!("{markdown}"),
            Err(err) => eprintln!("page failed: {err}"),
        }
    }
    Ok(())
}
```

依据：`src/lib.rs:545-590`。

### CLI：普通文档 OCR

```bash
focr pull
focr ocr page.png -o page.md
focr ocr page.png --json > page.json
```

依据：`README.md:85-103`、`src/cli.rs:117-160`。

### CLI：PDF 页码选择与跨页解析

```bash
focr ocr textbook.pdf --pages 1,3-7 --json > selected-pages.json
focr ocr textbook.pdf --pages 1-20 --multi-page -o textbook.md
```

依据：`src/cli.rs:304-323`、`src/cli.rs:1360-1371`。

### CLI：robot NDJSON

```bash
focr robot schema
focr robot run page.png | jq -c .
```

edu-fusion 如果消费 robot mode，必须逐行解析 NDJSON，不能把 stdout 当作单个 JSON 文档。成功 OCR 文本读取最后的 `run_complete.markdown`；失败读取 `run_error.error_kind`、`run_error.code`、`run_error.message`。依据：`src/robot.rs:1-36`、`src/robot.rs:52-81`。

## 运行与模型约束

1. **首次需要模型权重**：`focr pull` 下载 `.focrq` 模型和 tokenizer 到本地 cache。推理时不应联网。依据：`README.md:32-38`、`README.md:52-58`、`src/cli.rs:132-134`。
2. **默认模型路径**：library 默认读 `FOCR_MODEL_PATH`，否则使用 `models/unlimited-ocr.focrq`。edu-fusion 部署时应显式设置模型路径或在容器镜像/安装目录中固定模型文件。依据：`src/lib.rs:53-73`、`src/lib.rs:285-292`。
3. **线程预算**：`FOCR_THREADS` 覆盖线程数，否则使用物理核心数。edu-fusion 多租户部署时应设置该值，避免和主服务线程池互相抢占。依据：`src/lib.rs:136-160`。
4. **超时预算**：forward stage 默认 10 分钟，可用 `FOCR_STAGE_BUDGET_FORWARD_MS` 调整。大 PDF 或长文档应由 edu-fusion job queue 管理，不要放在同步 HTTP 请求链路里。依据：`src/lib.rs:75`、`src/lib.rs:686-720`。
5. **取消语义**：CLI Ctrl+C 和 library `request_shutdown()` 是协作式取消，在页边界或 decode step 检查。依据：`src/lib.rs:91-134`、`src/cli.rs:50-70`。
6. **PDF 限制**：项目目标是扫描 PDF 的纯 Rust in-process rasterization。出生数字文本/矢量 PDF 和 JPX/JBIG2 等无纯 Rust decoder 的页面需要明确错误或外部预栅格化。依据：`AGENTS.md` Product Shape、`Cargo.toml:60-79`。
7. **多页模式限制**：`--multi-page` 是一个跨页 pass，要求文档适合 32K context，不与 `--split-spreads` 或 `--extract-figures` 组合。依据：`src/cli.rs:317-323`、`src/cli.rs:1328-1343`、`src/lib.rs:592-602`。
8. **量化策略**：默认保守 int8 recipe，不应在 edu-fusion 生产中随意打开 experimental full int8。依据：`src/cli.rs:192-196`、`src/cli.rs:2029-2038`、`src/cli.rs:2154-2158`。

## 风险与待办

1. **README 与源码注释存在阶段差异**：README 描述当前 release 能力较完整，而部分早期源码注释仍提到 skeleton 或 Phase 计划。集成前应以当前源码、测试和 `focr --help` 为准。依据：`src/cli.rs:1-9` 与 `README.md:34-69` 存在叙述阶段差异。
2. **模型文件很大**：Unlimited-OCR 原始权重和 `.focrq` artifact 都是多 GB 级别，edu-fusion 需要设计模型缓存、磁盘空间检查、冷启动预热和部署分发策略。依据：`README.md:36-38`、`src/lib.rs:87-90`。
3. **长文档应异步化**：PDF、多页和图文混排 OCR 可能耗时较长，建议 edu-fusion 用后台 job + 状态查询，不要阻塞前端请求。
4. **错误处理必须按稳定错误码分类**：尤其区分 model_not_found、input_decode、timeout、cancelled、format_mismatch，避免把可恢复配置问题当作 OCR 质量问题。依据：`src/error.rs:31-77`。
5. **输出 schema 需要在 edu-fusion 侧固化**：建议把 `markdown`、`layout`、`figures`、`pages`、`engine_version`、`model_path/model_id`、`exit_code`、`warnings` 放进 edu-fusion 自己的 `OcrArtifact` schema，并保存原始 robot/JSON 输出用于追溯。

## 结论

edu-fusion 的 OCR 功能应使用 `franken_ocr` 作为本地 OCR 引擎。若 edu-fusion 有 Rust 后端或 native worker，优先直接嵌入 `OcrEngine` 并复用单例模型；否则用 `focr` sidecar，通过 `--json` 或 robot NDJSON 解析输出。默认能力以普通文档图片和扫描 PDF 到 Markdown/布局 JSON 为主，figure crop 和多页跨页解析可作为高级功能逐步接入。生产部署时需要重点处理模型分发、线程预算、job queue、超时取消和稳定错误码映射。
