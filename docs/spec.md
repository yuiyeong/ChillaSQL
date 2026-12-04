# ChillaSQL 기획서

Nov 11, 2026 · @Yuiyeong · 마지막 수정 Nov 20, 2026

## 1. 개요

ChillaSQL은 DataGrip을 대신해 혼자 쓰는 PostgreSQL 전용 Mac 데스크톱 클라이언트다. 터널이 필요한 DB는 접속 정보에 터널 명령을 붙여 두면 앱이 연결부터 종료까지 처리한다.

| 항목 | 내용 |
| --- | --- |
| 앱 이름 | ChillaSQL. 명령어와 설정 파일은 줄여서 `chilla`, `chilla.toml` |
| 사용자 | 본인 1명 |
| 실행 환경 | macOS |
| 지원 DB | PostgreSQL |
| 배포 | 로컬 빌드 후 직접 설치 (스토어 배포 없음). `.app`은 `scripts/build-app.sh`로 만들고 dev 빌드와 같은 code signing identity로 서명해 키체인이 같은 앱으로 봄 |
| 화면 | dark 테마 고정. 기본 창 크기 1512×982(14" MacBook Pro 기본 해상도) |
| 화면 언어 | 기본은 영어. 전역 설정 파일에서 한국어로 바꿀 수 있음. Rust가 보내는 오류 message도 영어이고, 한국어는 화면이 오류 kind별로 번역함. PostgreSQL 오류 메시지, SQL keyword, 설정 파일의 key, 결과 data는 번역하지 않음 |
| 글꼴 | 화면은 macOS system font(영문 SF Pro, 한글 Apple SD Gothic Neo). SQL 에디터와 결과 data는 D2Coding |

**만들지 않는 것**

- PostgreSQL 외 다른 DB 지원
- 팀 공유, 계정, 클라우드 동기화
- 스키마 비교, 마이그레이션 도구, ER 다이어그램
- Windows, Linux 지원
- 명령·파일·테이블을 한곳에서 찾는 창(명령 palette), `postgres://` URL 붙여넣기, 결과 안에서 찾기

## 2. 기술 스택

Tauri + React/TypeScript로 확정했다. 화면은 React로, DB 연결과 터널 관리는 Rust로 나눈다.

| 영역 | 선택 | 고른 이유 |
| --- | --- | --- |
| 앱 껍데기 | Tauri 2 | Electron보다 가볍고 Rust로 DB 연결을 직접 다룰 수 있음 |
| 화면 | React + TypeScript + Vite | 이미 쓰고 있는 스택 |
| 스타일 | Tailwind CSS | 이미 쓰고 있는 스택 |
| 화면 상태 | Zustand | 탭, 접속 상태 같은 전역 상태 관리 |
| SQL 에디터 | CodeMirror 6 + lang-sql | Monaco보다 가볍고 PostgreSQL 문법 지원 |
| SQL 포맷터 | sql-formatter | PostgreSQL 방언 지원, 화면 쪽에서 바로 실행 |
| SQL 파서 | pg\_query (PostgreSQL 실제 파서 기반) | 문장 나누기, 위험 쿼리 판별, 파라미터 인식을 정확하게 처리 |
| 결과 표 | TanStack Table + TanStack Virtual | 가상 스크롤로 보이는 행만 그림 |
| DB 드라이버 | tokio-postgres | 세션 고정, 쿼리 취소, 행 단위 스트리밍을 직접 제어 가능 |
| TLS | rustls | SSL 연결과 서버 인증서 검증. tokio-postgres만으로는 SSL 연결이 안 됨 |
| 비밀번호 저장 | keyring-core + apple-native-keyring-store (macOS 키체인) | OS가 암호화를 담당 |
| 터널 프로세스 | tokio::process | 터널 명령을 자식 프로세스로 실행하고 감시 |
| Lint, formatter | ESLint + Prettier, clippy + rustfmt | 화면과 Rust 양쪽의 코드 스타일과 구조 규칙을 도구로 확인 |
| 설정 파일 | TOML (serde) | 사람이 읽고 고치기 쉬움 |
| 화면 문구 | TypeScript dictionary(`en`, `ko`)와 `t(key)` | library 없이 type으로 `ko`에 빠진 key를 잡음. macOS menu(Rust)도 같은 key로 번역 |
| SQL 글꼴 | D2Coding 1.4.0 표준 build(ligature 없는 판), Regular와 Bold | 한글 폭이 영문의 정확히 2배. OFL-1.1이라 앱에 넣을 수 있음. [공식 release](https://github.com/naver/d2-coding-font/releases)에서 받고 subset하지 않음(Reserved Font Name). CSP가 `'self'`라 앱 안에 넣음 |
| 앱 내부 저장소 | SQLite (rusqlite) | 쿼리 기록, 열려 있던 탭, 최근 프로젝트 보관 |

결과 표는 TanStack 조합으로 시작하고, 6장의 성능 기준을 못 맞추면 canvas 기반 그리드로 교체한다.

## 3. 구조

```
화면 (React)                     Rust 코어                       외부
┌──────────────────┐  command   ┌──────────────────┐
│ 에디터, 결과 표,  │ ─────────▶ │ 세션 관리         │ ──────▶ PostgreSQL
│ 스키마 트리, 탭   │ ◀───────── │ 쿼리 실행         │
└──────────────────┘  Channel   │ 터널 관리         │ ──────▶ 터널 명령 (자식 프로세스)
                    (500행씩)  │ 비밀번호          │ ──────▶ macOS 키체인
                               └──────────────────┘
```

화면은 Rust 코어에 명령을 보내고 결과를 500행씩 나눠 받는다. 터널 명령이 있는 접속이면 터널 관리가 명령을 먼저 실행하고, 세션 관리는 열린 포트로 연결한다. 그 접속의 마지막 세션이 끊기면 터널도 끝낸다.

layer 구성과 의존 규칙은 [구조](architecture.md)에 있다.

## 4. 기능 요구사항

기능은 10개 영역으로 나뉜다. 각 기능이 어느 개발 단계에 들어가는지는 8장에 있다.

### 4.1 접속 관리

| 기능 | 동작 |
| --- | --- |
| 접속 정보 | host, port, database, user, password를 저장. 터널 유무와 관계없이 형식은 하나. 연결 대상을 고쳐 저장하면 그 접속을 쓰는 탭의 세션을 묻지 않고 닫음(다음 실행이 새 세션을 엶). 접속 추가는 이미 있는 이름을 거절 |
| 터널 옵션 | 접속 정보에 터널 명령을 추가할 수 있음. 비워 두면 바로 연결 (4.2) |
| 접속 테스트 | 저장 전에 연결 가능 여부 확인. 터널 명령이 있으면 터널까지 포함해 확인 |
| 접속별 색상 | 창 상단 bar(창 전체 폭), 탭, toolbar의 접속 표시에만 색을 써서 어느 DB인지 구분. 오류, 트랜잭션 같은 상태 표시에는 접속 색을 쓰지 않고 icon과 문장으로 구분. 고를 수 있는 색은 green, yellow, red, blue, purple. `chilla.toml`의 `color`에 다른 값이 있으면 프로젝트를 열지 않는다(모르는 key와 같다) |
| 탭의 접속 | 탭마다 접속 하나. 탭의 접속은 toolbar에서만 바꾸고, sidebar의 접속 목록은 추가와 수정에만 씀 |
| 읽기 전용 | 접속 단위로 켜고 끔. `chilla.toml`의 `read_only = true`(없으면 false)이면 세션과 스키마 조회 연결을 `default_transaction_read_only=on`으로 열어 서버가 쓰기를 거절함(SQLSTATE `25006`). 위험 쿼리 확인은 하지 않음. 임시 테이블도 거절됨. 이 값과 `statement_timeout`을 바꿔 저장하면 연결 대상을 바꾼 저장처럼 그 접속을 쓰는 탭의 세션을 닫고 스키마를 다시 읽음(열린 트랜잭션이 있으면 먼저 확인). 비밀번호는 지우지 않음 |
| SSL | `sslmode`로 선택: `disable`(기본값), `require`(암호화만), `verify-full`(서버 인증서와 host 이름까지 확인). `verify-full`은 `sslrootcert`로 신뢰할 CA 파일을 정할 수 있고, 없으면 macOS의 trust store로 확인 |

### 4.2 터널 연결 (선택)

접속 정보에 터널 명령을 넣어 두면 DB에 연결하기 전에 앱이 그 명령을 입력한 그대로 실행한다. 터널 CLI든 `ssh -L`이든 상관없다. 예: `ssh -N -L 25432:db.internal:5432 bastion`

세션 흐름은 (터널 실행) → DB connect → 작업 → DB disconnect → (터널 종료)다. 괄호 부분은 터널 명령이 있을 때만 실행된다.

| 상황 | 동작 |
| --- | --- |
| 터널 명령 없음 | 저장된 host와 port로 바로 연결 |
| 접속 시작 | 터널 명령을 자식 프로세스로 실행하고, 접속 정보의 host:port가 열리면 DB에 연결 |
| 포트가 열리지 않음 | 20초(기본값, 접속별 변경 가능) 안에 열리지 않으면 연결을 중단하고 명령의 오류 출력을 그대로 표시 (예: 터널 CLI의 로그인 만료) |
| 포트가 이미 열려 있음 | 명령을 실행하지 않고 바로 연결. 앱이 띄우지 않은 터널을 쓰는 중이라고 탭에 표시하고, 이 터널은 앱이 끊지 않음 |
| 여러 탭이 같은 접속 사용 | DB 연결은 탭마다 따로, 터널은 하나를 공유 |
| 접속 종료 | DB disconnect 후 터널 종료. 같은 접속을 쓰는 마지막 탭이 끊길 때 실행. 스키마를 읽는 연결도 그 접속을 쓰는 탭이 없어지면 닫는다 |
| 터널 끊김 | 실행한 프로세스나 그 자손(터널을 연 ssh 등)이 끝나면 1초 뒤 명령을 다시 실행. 포트가 열리면 횟수를 처음으로 돌리고, 연속 3회 실패하면 멈추고 오류를 표시. DB 세션은 그 탭의 다음 실행에서 새로 연다 |
| 재연결 후 | 세션이 새로 열리므로 SET 값, 임시 테이블 같은 세션 상태가 초기화됐다고 알림 |
| 트랜잭션 중 끊김 | 조용히 재연결하지 않고 트랜잭션이 유실됐다고 알림 |
| 앱 종료 | 열려 있는 세션을 모두 끊고 앱이 띄운 터널을 종료 |

터널 명령은 프로젝트 디렉토리에서 사용자의 login shell(`$SHELL -l -c`)로 실행해 Finder로 띄운 앱도 shell의 PATH를 쓴다. 대기 시간은 접속의 `tunnel_timeout`(초, 1~300)으로 바꾼다. 터널을 끌 때는 그 명령이 띄운 프로세스를 모두(process group과 자손 프로세스) 끝낸다. 터널 명령의 stdout은 버리고 stderr의 끝부분만 오류 표시에 쓴다.

### 4.3 트랜잭션

| 기능 | 동작 |
| --- | --- |
| 기본 모드 | Auto. 문장마다 자동 커밋 |
| Manual 전환 | 탭 단위로 전환. 첫 문장 실행 시 트랜잭션 시작(앱이 `BEGIN`을 먼저 보냄, 사용자가 쓴 `BEGIN`으로 열린 문장 0개의 트랜잭션은 `manual BEGIN`으로 표시), Commit과 Rollback 버튼 제공. 실행 중이어도 batch를 기다리는 중일 때만 Commit, Rollback, 모드 전환이 가능하고 쿼리를 읽는 동안은 먼저 Cancel해야 함 |
| 탭 = 세션 | 탭마다 전용 DB 연결 1개를 고정. 커넥션 풀을 쓰지 않음 |
| 열린 트랜잭션 표시 | 트랜잭션이 열려 있으면 탭에 경과 시간과 함께 표시하고 toolbar에 실행한 문장 수를 표시. 문장 수는 트랜잭션이 열린 채 성공한 문장만 셈. Auto 모드에서 직접 BEGIN을 실행한 경우도 표시하되 그 BEGIN은 문장 수에 세지 않음 |
| 닫기 전 확인 | 트랜잭션이 열린 상태로 탭 닫기, Auto 전환, 탭의 접속 바꾸기 시 Commit 또는 Rollback 선택. 앱 종료 시에는 트랜잭션이 열린 탭을 보여 주고 모두 Rollback하거나 취소만 고름(Commit하려면 취소하고 탭에서 직접). 접속의 연결 대상 저장과 프로젝트 바꾸기도 열린 트랜잭션이 있으면 먼저 확인하고, 탭이 둘 이상이면 앱 종료와 같이 모두 Rollback하거나 취소만 고름. Commit이 실패하면 오류를 보이고 "Commit and …"은 진행하지 않음. Dock의 Quit과 외부의 quit 요청은 확인할 수 없어 확인 없이 끝나고 서버가 되돌림 |
| 오류 후 상태 | 트랜잭션이 실패 상태가 되면 표시하고 Rollback 안내. 실패 상태에서는 Commit을 보내지 않음(서버가 `ROLLBACK`으로 처리하므로 Commit된 것처럼 보임) |

### 4.4 SQL 에디터

| 기능 | 동작 |
| --- | --- |
| Highlighting | PostgreSQL 문법 기준 (`::` 캐스팅, `$$` 블록, JSONB 연산자 포함) |
| Formatting | `Opt+Cmd+L`이나 toolbar 버튼으로 선택 영역이 있으면 그것만, 없으면 파일 전체를 정렬(`sql-formatter`, PostgreSQL 방언, keyword 대소문자 유지, 2칸 들여쓰기). 실행 취소 한 번으로 돌아감. 정렬하지 못하면(닫히지 않은 따옴표나 `/*` 등) 문서를 그대로 두고 이유를 toast로 알림. 화면 문구는 DataGrip을 따라 "Reformat" |
| 자동완성 | 키워드, 스키마, 테이블, 컬럼, 함수. 쿼리 안의 테이블 별칭 인식. 입력하면 바로 뜨고 키워드는 대문자로 넣음 |
| 오류 위치 | DB가 알려준 오류 위치부터 그 자리의 단어 끝까지(단어가 아니면 한 글자) 에디터에 wavy underline으로 표시. 보낸 문장의 위치는 그 뒤의 편집을 따라 옮김. 밑줄은 그 탭의 다음 실행이나 밑줄 범위를 건드리는 편집에서 지움. 결과의 오류 화면에서 Ln/Col을 보이고 Go to error로 그 자리에 커서를 둠 |
| 탭 | 여러 SQL 파일을 탭으로 열기 |
| 파일 저장 | 프로젝트 디렉토리에 `.sql` 파일로 저장. 연 뒤에 밖에서 바뀐 파일은 덮어쓰기 전에 확인하고, 밖에서 지워진 파일은 확인한 뒤 다시 만듦. 줄 끝이 CRLF인 파일은 CRLF로 저장 |
| 자동 보관 | 프로젝트마다 열려 있던 탭(순서, 활성 탭, 접속, 모드)과 저장하지 않은 내용을 앱 내부 저장소에 보관함. 마지막 변경 1초 뒤, 프로젝트를 바꾸기 전, 앱을 끝내기 전에 저장하고 프로젝트를 열면 복원함. 세션과 트랜잭션은 복원하지 않음. 그래서 프로젝트를 바꿀 때 저장하지 않은 탭을 묻지 않음(탭 닫기의 확인은 그대로). 앱을 시작하면 가장 최근 프로젝트를 열고, 열지 못하면 최근 프로젝트 목록 화면을 보임(최근 10개) |

### 4.5 쿼리 실행

| 기능 | 동작 |
| --- | --- |
| 실행 범위 | 커서가 있는 문장, 선택 영역, 파일 전체. 커서가 문장 밖이면 같은 줄의 앞 문장, 없으면 같은 줄의 뒤 문장을 실행하고, 그것도 없으면 실행하지 않음. 실행될 범위를 에디터에 배경과 왼쪽 선으로 표시하고, 실행 버튼 label도 범위에 맞춰 바뀜(문장 / 선택 영역) |
| 문장 나누기 | pg\_query의 scanner(PostgreSQL의 lexer)로 문장 경계를 판별. `$$` 블록, 문자열, 주석 안의 `;`는 경계로 보지 않음. 문법 오류가 있는 문장도 문장으로 나눔 |
| 여러 문장 실행 | 선택 영역이 문장 둘 이상이거나 Run file이면 순서대로 실행하고 `completed`가 아니면(오류, Cancel, 연결 끊김) 그 문장에서 멈추며 나머지는 `Not run`. 결과는 문장마다 별도 결과 탭으로 표시. 마지막이 아닌 문장은 Rust가 끝까지 읽고 첫 batch(500행, 4 MiB)만 보냄(`drain`). 버리면 cancel이 되어 `UPDATE … RETURNING`의 변경이 되돌려지기 때문임. 위험한 문장은 그 문장 차례에 확인함 |
| 취소 | 실행 중인 쿼리를 DB 쪽에서 중단 |
| 타임아웃 | 접속별 기본값 설정. `chilla.toml`의 `statement_timeout`(초 단위 정수, 1~86400, 없으면 서버 기본값)을 startup option으로 보냄. 시간이 지나 서버가 끊으면(SQLSTATE `57014`) "Timed out" 화면으로 알림 |
| 실행 정보 | 소요 시간, 영향받은 행 수 표시 |
| 파라미터 | `:id` 같은 변수에 값을 입력해 실행. pg\_query의 scanner로 `::` 캐스팅과 구분하고 `[ ]` 안의 `:`(slice)와 문자열, 주석 안의 `:name`은 파라미터로 보지 않음. 실행할 문장에 파라미터가 있으면 보내기 전에 에디터 오른쪽 아래의 dialog로 이름마다 값을 물음. 값은 SQL text에 그대로 들어가므로 문자열은 사용자가 따옴표를 씀. 값은 탭마다 이름별로 기억함. 위험 쿼리 확인과 기록은 값을 넣은 text를 보고, 서버 오류의 위치는 문서의 `:name` 자리로 옮겨 밑줄과 Go to error에 씀 |
| 실행 계획 | toolbar의 Explain 버튼이 문장 하나(커서 문장 또는 선택 영역)를 `EXPLAIN ANALYZE`로 실행함. 서버의 text 출력을 parse해 tree로 보고, 자기 시간(자식 시간을 뺀 시간)이 가장 큰 노드를 강조하며 원문도 볼 수 있음. 문장이 둘 이상이면 실행하지 않음 |

### 4.6 결과 표

| 기능 | 동작 |
| --- | --- |
| 나눠 가져오기 | 처음 500행만 가져오고 스크롤하면 이어서 가져옴. 행이 크면 500행이 되기 전에 끊음(4 MiB) |
| 받다 만 결과 | 같은 탭에서 다음 쿼리를 실행하면 남은 결과를 버림. 10분(기본값) 동안 더 가져오지 않으면 자동으로 닫아(`expired`) DB에 쿼리가 열려 있지 않게 함. 트랜잭션 안에서는 문장마다 savepoint를 두고, 버리거나 Cancel한 문장은 cancel한 뒤 savepoint로 되돌려 트랜잭션을 열린 채 둠 |
| 보관 상한 | 탭당 10만 행을 넘으면 앞쪽 행부터 버림. 버려진 구간은 자동으로 다시 조회하지 않고 "다시 실행해야 볼 수 있음"으로 표시. 행은 화면이 보관하고, 어디부터 보관할지는 Rust가 알려 줌 |
| 가상 스크롤 | 화면에 보이는 행만 그림 |
| 타입별 표시 | header에 컬럼 type을 보이고 숫자 type은 오른쪽 정렬. JSON/JSONB는 한 줄로 그리고 둘째 단계부터의 object와 array를 접음, 배열은 서버 text 그대로, NULL과 빈 문자열 구분, vector 같은 긴 값 줄임 표시. timestamptz는 세션을 열 때 Mac의 time zone을 startup option `TimeZone`으로 보내 서버가 Mac 시간으로 text를 만듦(이름을 못 얻으면 보내지 않고, 사용자의 `SET TimeZone`은 그대로 들음). 셀을 고르고 Shift+Enter를 누르면 옆 panel에 전체 값을 보여 줌(JSON은 들여쓰고 색을 칠함) |
| 표 조작 | 컬럼 너비 조절, 화면 내 정렬. header의 이름 부분을 누르면 오름차순, 내림차순, 정렬 없음 순으로 바뀌고(이름 뒤에 `↑`/`↓`) 한 번에 한 열만 정렬함. 숫자 type은 값의 크기로(수로 읽을 수 없는 값은 모든 수 뒤에 두고 문자열로 비교), 그 밖은 UTF-16 code unit 순(`COLLATE "C"`와 같은 순)으로 비교하고 NULL은 오름차순에서 끝, 내림차순에서 처음. 정렬한 동안은 스크롤로 다음 batch를 요청하지 않음. 일부만 받은 결과(받는 중, `cancelled`, `expired`, 앞 행을 버린 결과)를 정렬하면 받은 행만 정렬됐다고 표시 |
| 복사와 내보내기 | 셀, 행 복사(행은 header 없는 TSV, NULL은 빈 칸. 복사하면 알림. Apply 안 한 변경이 아니라 서버 값을 복사함). header 오른쪽의 `Export` 버튼에서 `Save as CSV…`, `Save as JSON…`을 고르고 기본 파일 이름은 `result.csv`, `result.json`. CSV, JSON 내보내기는 받은 행만(앞에서 버린 행 제외) 보이는 순서(정렬 반영)대로 서버 값으로 저장하고 SQL을 다시 보내지 않음. CSV는 첫 줄이 컬럼 이름이고 PostgreSQL `COPY … CSV HEADER`와 같은 규칙(UTF-8, 줄 끝 LF, NULL은 빈 칸), JSON은 행마다 object를 하나씩 담은 배열(NULL은 `null`, 숫자와 boolean은 JSON 값으로, 같은 이름의 컬럼은 key에 `_2`, `_3`을 붙이고 `json`/`jsonb`는 서버 text 그대로). 일부만 받은 결과면 받은 행만 저장했다고 알림 |
| 셀 편집 | PK가 있는 단일 테이블 결과에서 셀을 두 번 누르거나 고르고 `Enter`를 눌러 고치면(`Opt+Enter`는 줄바꿈, `Esc`는 취소, 우클릭 menu에 `Set NULL`과 `Revert value`) UPDATE로 반영. 결과 컬럼의 table OID와 attnum으로 단일 테이블인지 판별함(RowDescription). 표를 그리는 끝난 결과(`completed`, `cancelled`, `expired`)만 편집하고 행을 받는 중인 결과와 읽기 전용 접속은 편집하지 않음. 고친 셀은 표시해 두고 Apply 전에 보낼 UPDATE 문장(행마다 한 문장, PK로 행을 지정하고 `RETURNING`으로 서버가 저장한 값을 받음. 숫자 값은 정수만 따옴표 없이 쓰고 소수는 `'1.5'`처럼 따옴표로 감쌈)을 미리 보여 줌. Apply는 문장들을 한 단위로 보내고(Auto는 `BEGIN`…`COMMIT`, Manual과 트랜잭션 안은 savepoint) 문장마다 정확히 한 행이 바뀌어야 하며 아니면 전부 되돌리고 바뀐 값을 그대로 둠. Manual 모드의 트랜잭션은 열린 채 둠. 바뀐 값은 같은 탭의 다음 실행, release, 다른 결과의 편집 시작에서 버려짐. 편집할 수 없는 결과는 셀을 두 번 누르면 이유(여러 테이블, PK 없음, 계산한 컬럼 등)를 알림. 알려진 한계: self-join(`SELECT a.id, b.name FROM users a JOIN users b …`)은 RowDescription에 테이블 OID가 하나뿐이라 편집 가능으로 판정되어 다른 별칭 행을 고칠 수 있음(미리 보기 SQL과 "행이 정확히 하나" 검사가 안전장치) |

### 4.7 스키마 트리

| 기능 | 동작 |
| --- | --- |
| 탐색 | 활성 탭의 접속에서 스키마, 테이블, 뷰, 컬럼, 인덱스, 제약조건 |
| 지연 로딩 | 스키마, 테이블, 뷰, 컬럼은 접속 뒤 한 번에 불러와 메모리에 두고(자동완성), 인덱스와 제약조건은 처음 펼칠 때 조회 |
| 새로고침 | 수동 새로고침. 자동완성 정보도 함께 갱신 |
| 빠른 조회 | 테이블이나 뷰를 더블클릭하면 새 탭에서 앞 500행 조회. 트리 항목의 menu에서 앞부분 행 조회, DDL 보기, 이름 복사 |
| DDL 보기 | 테이블, partitioned table, view, materialized view의 생성문을 결과 panel에서 확인. 복사하거나 새 탭에 열 수 있고 Close로 닫음. 컬럼, 제약조건, 인덱스, 내부가 아닌 trigger, comment, UNLOGGED, 상속과 partition을 catalog로 조립하고 view는 `pg_get_viewdef`를 씀. owner, GRANT, RLS policy, tablespace, statistics, rule, publication은 넣지 않음 |

### 4.8 안전장치

| 기능 | 동작 |
| --- | --- |
| 읽기 전용 접속 | 세션을 읽기 전용으로 열어 DB가 쓰기를 거부하게 함 |
| 위험 쿼리 확인 | WHERE 없는 UPDATE와 DELETE(CTE 안 포함), DROP, TRUNCATE는 실행 전 확인. `EXPLAIN ANALYZE`는 안쪽 문장을 보고, `EXPLAIN`(ANALYZE 없음)과 `PREPARE`는 실행하지 않으므로 보지 않음. `DO` block, 함수 안의 문장, `ALTER TABLE … DROP COLUMN`도 보지 않고 parse가 실패하면 확인 없이 실행해 서버의 오류를 보여 줌. Manual 모드이거나 트랜잭션이 열려 있으면 Commit 전까지 되돌릴 수 있다고, Auto 모드에서 트랜잭션 밖이면 되돌릴 수 없다고 알림. 읽기 전용 접속에서는 확인하지 않고 실행해 DB의 거부를 그대로 보여 줌 |
| 환경 색상 | 4.1의 접속별 색상으로 운영과 스테이징 구분. "운영" 같은 환경 구분 항목은 따로 두지 않음 |

### 4.9 쿼리 기록

| 기능 | 동작 |
| --- | --- |
| 저장 | 서버에 보낸 쿼리(파라미터 값을 넣은 text), 시각, 접속, 소요 시간을 자동 기록. 문장마다 첫 응답을 받을 때 기록하고 오류로 끝난 문장도 기록함. 프로젝트마다 최근 10,000개만 남김 |
| 검색 | 검색어를 공백으로 나눈 단어가 모두 들어 있는 기록을 최근 것부터 200개 찾음. 대소문자를 구분하지 않음. 항목을 두 번 누르거나 `Enter`를 누르면 그 SQL로 새 탭을 열고(실행하지 않음) 접속이 있으면 그 접속을 고름 |

### 4.10 단축키

DataGrip의 macOS 기본 키맵과 같게 한다. 예: 쿼리 실행 Cmd+Enter, Formatting Opt+Cmd+L.

| 항목 | 내용 |
| --- | --- |
| 범위 | 실행, Formatting, Commit, Rollback, 탭 이동처럼 ChillaSQL에 있는 기능만 맞춤 |
| 변경 | 전역 설정 파일의 `[shortcuts]`에서 키를 바꿀 수 있음 (5장). key는 command 이름(`run`, `run_file`, `explain`, `cancel`, `save`, `new_tab`, `close_tab`, `next_tab`, `prev_tab`, `commit`, `rollback`, `reformat`, `open_project`), 값은 `"Opt+Shift+Cmd+Enter"`처럼 modifier(`Ctrl`, `Opt`, `Shift`, `Cmd`, 순서와 대소문자 무관)와 key 하나를 `+`로 이은 글자이고 `Cmd`가 꼭 있어야 함. key는 `A`–`Z`, `0`–`9`, `F1`–`F12`, `Enter`, `[` `]` `,` `.` `/` `;` `'` `-` `=` `` ` `` `\`. 쓰지 않은 command는 기본값이고 `run_file`과 `explain`은 기본값이 없음. 두 command가 같은 키이거나 app menu의 키 14개(`Cmd+Q`, `Cmd+H`, `Opt+Cmd+H`, `Cmd+M`, `Cmd+C`, `Cmd+V`, `Cmd+X`, `Cmd+A`, `Cmd+Z`, `Shift+Cmd+Z`, `Ctrl+Cmd+F`, `Cmd+=`, `Cmd+-`, `Cmd+0`)와 겹치면 오류이고, 오류면 전역 설정의 다른 오류처럼 파일 전체를 기본값으로 시작하고 첫 화면에 이유를 보임. OS나 에디터(CodeMirror)가 이미 처리하는 chord(`Shift+Cmd+3/4/5`, `Cmd+F` 등)는 경고 없이 받아들임. 화면의 단축키 표시와 `aria-keyshortcuts`는 바꾼 키를 따름. 결과 표 안의 key(값 보기 `Shift+Enter`, 편집 `Enter`)는 바꾸지 않음 |
| 화면 크기 | View menu의 Zoom In Cmd+=, Zoom Out Cmd+-, Actual Size Cmd+0(VS Code와 같음). 창 전체를 키우고 줄임. 한 단계 1.2배, -3단계(0.58배)부터 5단계(2.49배)까지. 단계는 앱 전체에 하나이고 앱 저장소에 남아 다시 열어도 유지됨. menu가 키를 받으므로 에디터 focus와 입력 소스에 상관없음. Shift+Cmd+=는 확대하지 않음 |
| M3의 키 | 실행 Cmd+Enter, 취소 Cmd+F2, 저장 Cmd+S, 새 탭 Shift+Cmd+L, 탭 닫기 Cmd+W, 다음 탭 Shift+Cmd+], 이전 탭 Shift+Cmd+[. 입력 소스와 무관하게 key의 위치로 판별. 접속 form이 열려 있는 동안은 동작하지 않음 |
| M4 이후의 키 | Formatting Opt+Cmd+L, 프로젝트 열기 Cmd+O(macOS 관례. DataGrip의 Cmd+O는 database object 찾기이고 프로젝트 열기 단축키는 없음), 값 보기 Shift+Enter(DataGrip의 "Open in Value Editor"와 같음), Commit Opt+Shift+Cmd+Enter, Rollback Opt+Shift+Cmd+Z. Commit은 DataGrip의 `Console.Transaction.Commit`과 같고, DataGrip에 단축키가 없는 Rollback은 디자인의 값을 씀 |

## 5. 프로젝트 디렉토리

디렉토리 하나가 프로젝트 하나다. 설정 파일이 있는 디렉토리를 열면 그 안의 접속 목록과 SQL 파일이 프로젝트로 묶인다. 설정 파일이 없는 디렉토리를 열면 앱이 `[project]`만 든 `chilla.toml`을 만들 수 있다. SQL 파일 목록에는 `.`으로 시작하는 이름, `node_modules`, `target`, symlink가 빠지고, 16 MiB를 넘는 파일은 열지 않는다.

```
my-service/
├── chilla.toml        접속 목록과 프로젝트 설정 (비밀 정보 없음)
├── queries/
│   ├── users.sql
│   └── billing/
│       └── refunds.sql
└── scratch.sql
```

chilla.toml 예시:

```toml
[project]
name = "my-service"

# 운영: public IP로 바로 접속 (터널 없음)
[connections.production]
host = "203.0.113.10"
port = 5432
database = "app"
user = "app_user"
sslmode = "require"        # 서버 인증서까지 확인하려면 "verify-full"
# sslrootcert = "certs/ca.pem"   # verify-full에서 이 CA만 신뢰
color = "red"

# 스테이징: 터널 명령을 먼저 실행한 뒤 접속
[connections.staging]
host = "localhost"
port = 25432
database = "app"
user = "postgres"
tunnel = "ssh -N -L 25432:db.internal:5432 bastion"
# tunnel_timeout = 30   # 포트가 열리기를 기다리는 초. 없으면 20
color = "yellow"

[connections.local]
host = "localhost"
port = 5432
database = "app"
user = "postgres"
color = "green"
```

| 저장 위치 | 들어가는 것 |
| --- | --- |
| 프로젝트 디렉토리 | 설정 파일(접속 정보와 터널 명령, 비밀번호 제외), `.sql` 파일. git에 올려도 안전 |
| 전역 설정 파일 `~/.config/chilla/config.toml` | 단축키(M10), 결과 보관 상한, 화면 언어, 에디터 글꼴과 크기처럼 모든 프로젝트에 적용되는 설정. 앱 시작 때 한 번 읽고 바꾸면 다시 시작해야 반영됨. 파일이 없으면 기본값이고 만들지 않음. 형식이 틀리거나 모르는 key, 범위를 벗어난 값이 있으면 기본값으로 시작하고 첫 화면에 오류 dialog로 이유를 보임 |
| 전역 설정의 key | `language`(`"en"` \| `"ko"`, 기본 `"en"`), `editor.font`(CSS font-family 이름, 기본 `"D2Coding"`, 없으면 D2Coding으로 대신 그림), `editor.font_size`(px, 10~32, 기본 15), `results.retained_rows`(1000~1000000, 기본 100000), `results.idle_timeout`(받다 만 결과를 닫는 초, 60~86400, 기본 600), `shortcuts.<command>`(단축키. `[shortcuts]` table, 값 형식은 4.10, 기본값은 4.10의 키) |
| macOS 키체인 | 모든 접속의 비밀번호. 프로젝트 경로와 접속 이름으로 구분하므로 디렉토리를 옮기면 다시 입력 |
| 앱 내부 저장소 (SQLite) | 프로젝트마다 최근 10,000개의 쿼리 기록(`query_history` table), 열려 있던 탭과 저장하지 않은 내용, 최근 프로젝트 목록. 위치는 `~/Library/Application Support/com.yuiyeong.chillasql/chilla.sqlite3`. 열지 못하면 최근 프로젝트와 자동 보관 없이 앱이 뜨고 오류 dialog를 보임 |

## 6. 성능 기준

결과가 아무리 커도 화면이 멈추지 않는 것이 기준이다. 아래 수치는 제안한 목표값이며 써 보면서 조정한다.

| 항목 | 목표 | 달성 방법 |
| --- | --- | --- |
| 앱 시작부터 프로젝트 화면까지 | 1초 이내 | 스키마 정보는 접속 후 뒤에서 불러옴 |
| 첫 결과 표시 | DB 응답 후 0.1초 이내 | 처음 500행만 받아 바로 그림 |
| 결과 표 스크롤 | 100만 행 결과에서도 끊김 없음 | 가상 스크롤, 나눠 가져오기 |
| 에디터 입력 | 1만 줄 파일에서도 지연 없음 | CodeMirror의 보이는 영역만 처리 |
| 자동완성 표시 | 0.05초 이내 | 스키마 정보를 메모리에 보관 |
| 쿼리 취소 | 1초 이내 반응 | DB에 취소 요청을 별도 연결로 전송 |
| 메모리 | 탭당 최대 10만 행 보관 (기본값, 설정에서 변경 가능) | 상한을 넘으면 앞쪽 행부터 버림. 자동으로 다시 조회하지 않음 (4.6) |

쿼리 실행은 전부 Rust 쪽 비동기로 처리해 화면 스레드를 막지 않는다.

## 7. 보안

비밀번호는 파일에 쓰지 않고 macOS 키체인에만 둔다. 암호화와 잠금 해제는 OS가 맡으므로 앱이 암호화 키를 따로 관리하지 않는다.

| 대상 | 처리 |
| --- | --- |
| 접속 비밀번호 | 키체인에 저장. 항목은 프로젝트 경로와 접속 이름으로 구분(service `com.yuiyeong.chillasql`, account `<프로젝트 디렉토리 절대 경로>::<접속 이름>`). 설정 파일에는 password 항목 자체가 없고, 있으면 프로젝트를 열지 않음. 접속의 연결 대상(host, port, database, user, SSL 설정, 터널)을 바꿔 저장하면 저장된 비밀번호를 지움. 프로젝트에 없던 이름으로 저장할 때도 남아 있던 비밀번호를 지우며, 지우는 일은 설정 파일을 쓰기 전에 함. 키체인이 지우기를 거부하면(다시 빌드한 앱은 이전 빌드가 만든 항목을 지우지 못함) 입력한 새 비밀번호로 덮어쓰고, 새 비밀번호가 없으면 저장하지 않음 |
| 전송 구간 | public IP 접속은 SSL 사용. `require`는 암호화만 하고, `verify-full`은 서버 인증서까지 확인 |
| 터널 명령 | 설정 파일에 평문으로 저장. 명령 안에 토큰이나 비밀번호를 직접 쓰지 않음 |
| 설정 파일 | 비밀 정보가 들어가지 않도록 저장 시 검사 |
| 쿼리 기록 | 앱 내부 저장소에 평문 보관. 쿼리 본문에 비밀 값을 직접 쓰면 기록에 남는다는 점은 감수 |
| 로그 | 접속 문자열과 비밀번호는 로그에 남기지 않음 |
| 화면과 Rust 사이 | 비밀번호는 Rust 쪽에만 두고 화면 쪽으로 넘기지 않음. CSP로 앱 자신의 script만 실행 |

## 8. 개발 단계

4단계로 나누고, 3단계가 끝나면 DataGrip 없이 일할 수 있는 상태가 된다. 각 단계는 끝날 때마다 실제로 써 보고 다음으로 넘어간다. 1단계는 기능이 모자라 실제로 쓰지 않고 2단계로 넘어갔다(2026-11-19).

| 단계 | 들어가는 기능 | 완료 기준 |
| --- | --- | --- |
| 1. 뼈대 | 프로젝트 열기, 터널 없는 접속, SSL, 키체인 저장, 접속 테스트, 에디터와 Highlighting, 문장 나누기(SQL 파서), 커서 문장과 선택 영역 실행, 실행 정보, 결과 표(가상 스크롤, 나눠 가져오기, 보관 상한, 컬럼 너비), 셀과 행 복사, 쿼리 취소, 탭 = 세션 구조, 기본 단축키, 화면 디자인 적용, 영어 화면 문구, D2Coding | 로컬 DB에서 100만 행 결과를 끊김 없이 스크롤 |
| 2. 터널과 트랜잭션 | 터널 명령 실행과 감시, 재연결과 재시도 제한, disconnect 시 터널 종료, Auto와 Manual 전환, 열린 트랜잭션 표시, 닫기 전 확인, 접속별 색상, 위험 쿼리 확인, 받다 만 결과 자동 닫기 | 터미널 없이 터널 뒤의 staging DB에 접속해 Manual 트랜잭션을 Commit, Rollback |
| 3. 매일 쓰는 편의 | 스키마 트리, 빠른 조회, 자동완성, Formatting, 타입별 표시, 오류 위치, 읽기 전용, 타임아웃, 파일 전체 실행과 여러 결과 표시, 저장하지 않은 탭 자동 보관, 전역 설정 파일, 한국어 화면 문구와 언어 설정 | 하루 업무를 DataGrip 없이 처리 |
| 4. 나머지 | 쿼리 기록, 셀 편집, 내보내기, EXPLAIN ANALYZE, DDL 보기, 파라미터, 화면 내 정렬, 단축키 변경 | 4장의 모든 기능 동작 |

탭 = 세션 구조는 나중에 바꾸기 어려워서 1단계에 넣었다. 2단계의 Manual 트랜잭션이 이 구조 위에 올라간다. 운영 DB에는 접속별 색상과 위험 쿼리 확인이 들어가는 2단계가 끝난 뒤부터 접속한다.

## 9. 미정 사항

앱 이름, 운영 DB 접속 방식, 터널 대기 시간, 결과 보관 상한은 정해져 각 장에 반영되어 있다.

검토하면서 새로 넣은 기본값 두 개는 써 보면서 조정한다.

- [ ] 받다 만 결과를 자동으로 닫는 시간: 10분
- [ ] 터널 재실행 연속 실패 허용 횟수: 3회

디자인(2026-11-18)에서 남은 것은 모두 마일스톤에서 정해 각 장에 반영되어 있다.
