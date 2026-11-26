# M11 화면 확대·축소 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** VS Code처럼 `Cmd+=`로 화면 전체를 키우고 `Cmd+-`로 줄이고 `Cmd+0`으로 되돌린다. 크기는 앱을 다시 열어도 남는다.

**Architecture:** View menu에 Zoom In, Zoom Out, Actual Size 항목을 두고 accelerator로 키를 받는다(화면의 keydown이 아니라 menu가 받으므로 focus와 입력 소스에 상관없다). 한 단계는 1.2배이고 단계 계산은 domain의 `ZoomLevel`이 한다. `App`이 지금 단계를 들고 앱 저장소(SQLite)에 남기며, Tauri 쪽은 menu event를 `App::change_zoom`에 넘기고 돌려받은 배율로 `WebviewWindow::set_zoom`을 부른다.

**Tech Stack:** Rust(`chilla-core`, Tauri 2.12 menu, rusqlite)

**Spec:** `docs/spec.md` 4.10(이 마일스톤에서 "화면 크기" 행을 더한다)

## Global Constraints

- 한 단계는 배율 1.2배다. 배율은 `1.2^level`이고 level은 -3부터 5까지다(0.58배–2.49배). 기본값은 0(1배)이다.
- 키: Zoom In `Cmd+=`, Zoom Out `Cmd+-`, Actual Size `Cmd+0`. menu label은 en `Zoom In`/`Zoom Out`/`Actual Size`, ko `확대`/`축소`/`실제 크기`.
- 새 menu 키는 `MENU_KEYS`에 더해 `[shortcuts]`에 줄 수 없게 한다(기획서 4.10의 "app menu의 키" 목록도 함께 고친다).
- 단계는 앱 전체에 하나다. 프로젝트마다 따로 두지 않는다(사용자 결정, 2026-11-26).
- 저장소를 열지 못했거나 읽기·쓰기가 실패해도 zoom은 동작한다. 저장만 하지 않는다.
- 저장소 schema는 2에서 3으로 올린다. 옛 버전(0, 1, 2) 파일은 올려서 열고 모르는 버전은 열지 않는다(지금 규칙).

## Review Focus

- 키를 빠르게 여러 번 누름: 단계가 하나씩 차례로 오르고 저장된 값이 마지막 단계와 같아야 한다 → Task 2의 `change_zoom_steps_in_order` test.
- 끝 단계에서 더 누름: 5에서 Zoom In, -3에서 Zoom Out은 그대로 머문다 → Task 1 test.
- 저장된 값이 범위 밖(옛 앱이나 손으로 고친 파일): 범위 안으로 잘라서 쓴다 → Task 1 `from_stored` test.
- schema 2인 기존 사용자 파일: 최근 프로젝트·탭·기록을 잃지 않고 3으로 올라간다 → Task 2 migrate test.
- `Shift+Cmd+=`(VS Code에서도 확대): accelerator가 `Cmd+=`뿐이면 받지 못할 수 있다 → Task 3 앱 확인 항목.

---

### Task 1: `ZoomLevel` domain

**Files:**
- Create: `crates/chilla-core/src/domain/zoom.rs`
- Modify: `crates/chilla-core/src/domain/mod.rs` (`mod zoom; pub use zoom::{ZoomChange, ZoomLevel};`)

**Interfaces:**
- Produces:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)] pub struct ZoomLevel(i8)`
  - `pub enum ZoomChange { In, Out, Reset }` (`Debug, Clone, Copy, PartialEq, Eq`)
  - `ZoomLevel::MIN = -3`, `ZoomLevel::MAX = 5` (`i8` 상수)
  - `fn apply(self, change: ZoomChange) -> ZoomLevel` (끝에서는 그대로)
  - `fn factor(self) -> f64` (`1.2_f64.powi(level)`)
  - `fn from_stored(value: i64) -> ZoomLevel` (범위 밖은 MIN/MAX로 자름)
  - `fn value(self) -> i64`

- [x] **Step 1: test를 쓴다** (`zoom.rs`의 `mod tests`)
  - `apply_steps_one_level`: `ZoomLevel::default().apply(In).value() == 1`, `.apply(Out).value() == -1`, `from_stored(4).apply(Reset) == ZoomLevel::default()`
  - `apply_stops_at_the_ends`: `from_stored(5).apply(In).value() == 5`, `from_stored(-3).apply(Out).value() == -3`
  - `factor_is_1_2_per_level`: level 0 → 1.0, 1 → 1.2, -1 → 1/1.2, 2 → 1.44 (차이 `< 1e-9`)
  - `from_stored_clamps`: `from_stored(100).value() == 5`, `from_stored(-100).value() == -3`, `from_stored(i64::MIN).value() == -3`
- [x] **Step 2: `cargo test -p chilla-core zoom` 실행, compile 실패 확인**
- [x] **Step 3: 구현**
- [x] **Step 4: `cargo test -p chilla-core zoom` 통과 확인**
- [x] **Step 5: commit** `feat: 화면 확대 단계를 계산하는 ZoomLevel을 더함`

### Task 2: 저장소와 `App::change_zoom`

**Files:**
- Modify: `crates/chilla-core/src/application/ports.rs` (`AppStore`)
- Modify: `crates/chilla-core/src/infrastructure/sqlite_store.rs` (schema 3, `preferences` table)
- Modify: `crates/chilla-core/src/application/test_support/mod.rs` (`FakeStore`)
- Modify: `crates/chilla-core/src/application/app.rs`

**Interfaces:**
- Consumes: Task 1의 `ZoomLevel`, `ZoomChange`
- Produces:
  - `AppStore::zoom_level(&self) -> Result<Option<i64>, StoreError>`, `AppStore::save_zoom_level(&self, level: i64) -> Result<(), StoreError>`
  - `App::zoom_level(&self) -> ZoomLevel` (async. 저장된 값, 없거나 읽지 못하면 기본값. 읽은 값은 `App`이 기억한다)
  - `App::change_zoom(&self, change: ZoomChange) -> ZoomLevel` (async. 기억한 값(처음이면 `zoom_level`)에 `apply`하고 저장한 뒤 새 단계를 돌려준다. 저장 실패는 `eprintln!`만 하고 단계는 바뀐다)

- [x] **Step 1: sqlite test를 쓴다** (`sqlite_store.rs`의 test)
  - `zoom_level_round_trips`: 새 파일에서 `zoom_level()`이 `None`, `save_zoom_level(2)` 뒤 `Some(2)`, 다시 `save_zoom_level(-1)` 뒤 `Some(-1)`, 파일을 다시 열어도 `Some(-1)`
  - `migrates_version_2_files`: `user_version = 2`이고 v2 table(`RECENT_AND_WORKSPACES`, `QUERY_HISTORY`)과 최근 프로젝트 한 줄이 있는 파일을 열면 `user_version == 3`, 최근 프로젝트가 그대로이고 `zoom_level()`이 `None`
  - 기존 버전 test(0, 1, 모르는 버전)의 기대 버전을 3으로 고친다
- [x] **Step 2: App test를 쓴다** (`app.rs`의 test, `FakeStore` 사용)
  - `zoom_level_reads_the_store`: store에 3을 저장해 두면 `zoom_level().await.value() == 3`
  - `change_zoom_steps_in_order`: `change_zoom(In)`을 세 번 동시에(`tokio::join!`) 부르면 돌려받은 값이 {1, 2, 3}이고 store의 값이 `Some(3)`
  - `change_zoom_without_a_store_still_changes`: store 없이 만든 App에서 `change_zoom(In).await.value() == 1`
  - `change_zoom_survives_a_failing_store`: `store.fail(true)` 뒤 `change_zoom(Out).await.value() == -1`
- [x] **Step 3: `cargo test -p chilla-core zoom` 실행, compile 실패 확인**
- [x] **Step 4: 구현**
  - table: `CREATE TABLE IF NOT EXISTS preferences (key TEXT PRIMARY KEY, value INTEGER NOT NULL);`, key는 `'zoom_level'`. migrate: 0 → 세 table 모두, 1 → `QUERY_HISTORY` + `PREFERENCES`, 2 → `PREFERENCES`. 파일 맨 위 doc 주석의 버전 설명도 고친다.
  - `App`에 `zoom: tokio::sync::Mutex<Option<ZoomLevel>>`를 두고, `change_zoom`은 lock을 쥔 채 저장까지 끝내 동시 호출을 차례로 처리한다.
- [x] **Step 5: `cargo test -p chilla-core` 통과 확인**
- [x] **Step 6: commit** `feat: 화면 확대 단계를 앱 저장소에 남김`

### Task 3: View menu와 창 배율

**Files:**
- Modify: `src-tauri/src/menu.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `crates/chilla-core/src/domain/shortcuts.rs` (`MENU_KEYS`)
- Modify: `docs/spec.md` 4.10, `docs/milestones.md`, `docs/progress.md`

**Interfaces:**
- Consumes: Task 1의 `ZoomChange`, `ZoomLevel::factor`, Task 2의 `App::zoom_level`, `App::change_zoom`
- Produces: `menu::zoom_change(id: &str) -> Option<ZoomChange>`, menu id 상수 `ZOOM_IN_ID = "zoom_in"`, `ZOOM_OUT_ID = "zoom_out"`, `ACTUAL_SIZE_ID = "actual_size"`

- [x] **Step 1: test를 쓴다**
  - `menu.rs` `labels_follow_the_language`에 `zoom_in`, `zoom_out`, `actual_size` label을 더한다(en `Zoom In`/`Zoom Out`/`Actual Size`, ko `확대`/`축소`/`실제 크기`)
  - `menu.rs` `zoom_items_map_to_changes`: `zoom_change("zoom_in") == Some(In)`, `"zoom_out"` → `Out`, `"actual_size"` → `Reset`, `"quit"` → `None`
  - `shortcuts.rs`: `MENU_KEYS`의 길이를 14로 바꾸면 `merge_rejects_conflicts_and_menu_keys`가 새 키(`Cmd+=`, `Cmd+-`, `Cmd+0`)도 검사한다. `[shortcuts] run = "Cmd+="`가 `shortcuts.run: Cmd+= is an app menu key` 오류인지 한 줄 더한다(simplify에서 지움. 바로 아래의 `for menu in MENU_KEYS` loop가 새 키까지 검사한다)
- [x] **Step 2: `cargo test -p chillasql menu` 와 `cargo test -p chilla-core shortcuts` 실행, 실패 확인** (crate 이름은 `src-tauri/Cargo.toml`의 `name`을 쓴다)
- [x] **Step 3: 구현**
  - View submenu: Zoom In(`CmdOrCtrl+=`), Zoom Out(`CmdOrCtrl+-`), Actual Size(`CmdOrCtrl+0`), separator, fullscreen. 모듈 doc 주석에 View 항목을 적는다.
  - `on_menu_event`: `zoom_change(id)`가 있으면 `tauri::async_runtime::spawn`에서 `core.change_zoom(change)`를 부르고 `main` 창에 `set_zoom(level.factor())`.
  - `setup`: `app.manage(core)` 앞에서 `tauri::async_runtime::block_on(core.zoom_level())`로 읽어 `main` 창에 `set_zoom`. 1배면 부르지 않는다.
- [x] **Step 4: `pnpm check` 통과 확인**
- [x] **Step 5: 앱 확인** (`scripts/build-app.sh --debug`, 진행상황 "앱 동작 확인 방법")
  - `Cmd+=` 두 번 → 글자와 화면이 커짐, `Cmd+-` → 한 단계 작아짐, `Cmd+0` → 처음 크기
  - SQL 에디터에 focus가 있을 때도 같음(에디터에 `=`나 `-`가 입력되지 않음)
  - 한글 입력기가 켜진 상태에서 key code로 `Cmd+=`(key code 24)을 보내도 커짐
  - 키운 채 앱을 끝내고 다시 열면 키운 크기로 열림
  - `Shift+Cmd+=`가 확대되는지 본다. 안 되면 화면의 `useShortcuts`가 아니라 menu 쪽에서 받을 방법을 찾고, 없으면 결정 기록에 남긴다
- [x] **Step 6: 문서**
  - 기획서 4.10 표에 행 `| 화면 크기 | View menu의 Zoom In Cmd+=, Zoom Out Cmd+-, Actual Size Cmd+0. 한 단계 1.2배, -3단계(0.58배)부터 5단계(2.49배)까지. 앱 저장소에 남아 다시 열어도 유지 |`, "app menu의 키 11개" 목록을 14개로 고친다
  - `docs/milestones.md`에 M11, `docs/progress.md`의 마일스톤 표와 결정 기록(menu로 받는 이유, 1.2배 단계)
- [x] **Step 7: commit** `feat: Cmd+=, Cmd+-, Cmd+0으로 화면을 확대하고 축소함`
