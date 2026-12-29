# Architecture decision register

These decisions describe the approved design. Implementation status is tracked separately in the [roadmap](../architecture/README.md#roadmap). Record superseding decisions with their reasons and links. Keep the original history.

| ADR | Decision | Reason and consequence |
| --- | --- | --- |
| 001 | Modular monolith with application-owned ports | One deployment keeps homelab operation simple. Enforce boundaries in Cargo. |
| 002 | Rust for production | Prioritize predictable resource use. Measure the actual workload as it develops. |
| 003 | Independent processing and acquisition | Manual downloads work without a privileged bank session. |
| 004 | CSV and XLSX input first | Trusted readers determine transaction rows. PDFs supply missing evidence. |
| 005 | Format-independent financial model | Preserve fields and provenance that a given export cannot represent. |
| 006 | Exact monetary arithmetic | Use checked decimals or minor units and explicit precision for exchange rates. |
| 007 | Evidence-based verification | Balance and row-level checks complement one another. Model agreement alone cannot release data. |
| 008 | Private human review | Block affected accounts on critical uncertainty. Revalidate decisions before export. |
| 009 | Stable transaction identities | Prefer bank IDs. Preserve legitimate identical purchases and surface unresolved overlaps. |
| 010 | Immutable revisions | Trace corrections to prior exports. Treat genuine refunds as separate entries. |
| 011 | SQLite with configurable retention | Default to persistence. Explain reduced recovery in hybrid or stateless operation. |
| 012 | Contiguous completion cursor | Later successes cannot skip unfinished statements. Persist page progress when allowed. |
| 013 | Provider abstraction and local privacy defaults | Optional Ollama, OpenAI and Anthropic adapters. Redact by default on cloud opt-in. Require separate full-content consent. |
| 014 | Separate orchestration from extraction | Minimize MCP data exposure. Document models cannot run tools or approve results. |
| 015 | OFX credit card export first | Validate against independent readers. Require balance evidence even on CSV-first imports. |
| 016 | MCP first | Begin with local stdio. Future authenticated remote transport, CLI and scheduler reuse the same application layer. |
| 017 | One owner, isolated workspaces | Keep business and personal access, settings, evidence and exports separate. |
| 018 | Self-hosted deployment | Plan for Docker with read-only inbox and separate private state and outbox. |
| 019 | Synthetic CI and opt-in local acceptance | Keep genuine statements and derived private fixtures out of Git and hosted tests. |
| 020 | Defer bank automation | Require enforceable read-only capabilities before considering browser access. |
| 021 | Develop on macOS and Linux | Use a shared POSIX check script and native CI runners for both systems. Keep deployment decisions separate. |
| 022 | Explicit source formats | Name each recognized format, such as CSV or XLSX, so a routing plan states which reader it needs. Adding a format is a contract change. |
| 023 | XLSX goes to review until a reader exists | Narrows 004 and 022. The first release needs CSV only. XLSX stays a recognized format, but routing never plans a read that nothing can perform. |
| 024 | Read paired PDFs without AI | The CSV lacks the balance and account identity that export needs, so the normal case must not depend on a model. PDF-only statements wait for the AI stage. |
| 025 | Store money as whole cents in CAD, USD or AUD | Refines 006. Integers cannot round, and every operation checks currency and overflow. A currency without exactly 100 cents to the unit needs a new decision. |
| 026 | Use jiff for dates | Rust's standard library has no calendar dates. The official Rust MCP library also depends on jiff. Statement dates carry no time zone, so none is assumed. |
| 027 | One reader for CSV statements from any bank | Columns are found by name and the file's own rows settle the date order and sign. No bank is named in code, tests or docs. A layout that cannot be read is fixed for every bank that uses it. |
| 028 | Ask the owner instead of guessing | A wrong date order or sign still produces believable transactions. When a file leaves a fact unclear, the reader lists it and the owner confirms it. |
| 029 | Read CSV one line at a time with the csv library | Reading a whole file lets an unclosed quote swallow the next row without an error. A field that contains a line break is reported instead of read. |
| 030 | Never invent a transaction ID | Refines 009. The bank's own ID is kept when the file has one. Otherwise the transaction has no ID and is exported without one. A made-up ID would look like evidence from the bank. |
| 031 | Read PDF text with pdf_oxide | It limits how far a file can unpack and nest, and reports text it had to leave out. In tests on small hostile files, hayro-interpret ran for over 20 seconds without finishing or used over 1 GB of memory. pdf-extract has about 20 open crash reports. lopdf gives no word positions, and MuPDF's AGPL license conflicts with an undecided license. The cost is about 115 more crates and a library about a year old, so the reader adds its own limits. |
| 032 | Refuse a PDF that is damaged or only partly readable | Refines 024. A repaired file can lose text without a visible sign. The owner downloads it again. |
| 033 | Report differences between a CSV and its PDF, never resolve them | Refines 007. Either source can be wrong, so choosing one would hide the contradiction. |
| 034 | Keep only the last four digits of an account number | They are enough to tell the owner's accounts apart, and a full number would be sensitive to store. Two accounts that share four digits need the owner's decision. |
| 035 | Keep the foreign amount, its currency and the exchange rate as printed | Refines 006. Some PDF statements print all three, and a CSV may have none of them. A printed rate is rounded, so multiplying by it can miss the real charge. StatementProof never calculates with it, and the charged amount stays the one the bank states. The reader does not collect these details yet. That waits for the OFX stage, if the export needs them. |
| 036 | Open files with cap-std | Refines 017. It resolves paths and links from an open folder, so a file swapped for a link after a check is still refused. A check on the path text alone would miss that. `pathrs` and `openat2` only work on Linux. The cost is about 12 more crates. |
| 037 | Fingerprint files with SHA-256 | The sha2 library was already a dependency of the PDF reader. Only byte-for-byte copies count as duplicates. A PDF downloaded twice can differ in bytes, and then both go to review. |
| 038 | Pair a CSV with a PDF that shares most of its transactions | A perfect match would hide a contradiction as a missing PDF. Any single shared purchase would confuse two cards of one owner. A file name never counts. |
| 039 | Hold back a PDF while a possible CSV is unread | Refines 024. Otherwise a new CSV layout would send its PDF to a model and the same transactions could be read twice. |
| 040 | Set aside CSV rows that a PDF does not cover | Refines 033. A CSV often spans other dates than its PDF, and flagging every extra row would bury the real differences. A row set aside is listed and never verified by that PDF. |
| 041 | Let the PDF settle a row near the edge of its period | A CSV may give only the transaction date, and the bank may post the row in the next period. If the PDF has the entry, the row is covered. If not, a row before the period or in its last 7 days is set aside. Posting usually takes 1 to 3 business days, so 7 days leaves room for holidays. |
| 042 | Write OFX 2 with our own small writer and check it with separate code | Refines 015. Every OFX library we tried refuses a transaction without a FITID, which 030 requires us to allow. quick-xml escapes the text and roxmltree reads the file back. A test also reads a file with IDs through ofx-kit, a reader by someone else. |
| 043 | Export the last four digits as the account ID | Refines 034. OFX requires an account ID, and StatementProof never keeps the full number. An importer may ask which account to use the first time. |
| 044 | Name an export by its content and never overwrite one | A repeated export stays one file, and a corrected one never replaces what the owner may already have imported. |
| 045 | One SQLite file for each workspace, through rusqlite | Refines 011 and 017. A query cannot reach another workspace by mistake, and one workspace can be backed up or deleted alone. rusqlite brings its own SQLite, so every system runs the same version. sqlx would add an async runtime. rusqlite_migration keeps the version in the file and refuses one from a newer program. |
| 046 | Identify a statement by account digits, currency and period | Refines 009. A CSV can cover any dates, but only the PDF's period decides what is recorded, so overlapping CSVs cannot create duplicates. Two statements that share days without a matching balance go to review. |
| 047 | Accept a correction only when every transaction has one clear partner | Refines 010. A changed statement whose transactions cannot all be paired goes to review, because adding the leftovers could count a purchase twice. |
| 048 | Save a result together with its checkpoint | Refines 012. One database transaction holds both, so a crash cannot lose a finished statement or skip an unfinished one. |
| 049 | Three retention modes, and forgetting never undoes itself | Refines 011. The default keeps everything. Hybrid forgets transactions some days after their export and keeps what recognizes the statement. Stateless writes nothing. |
| 050 | Answer an assistant over standard input and output with rmcp | Refines 014. rmcp is the official Rust library for the protocol. Without a network port there is nothing to log in to, and the assistant starts and stops the program itself. |
| 051 | Five tools that answer with counts, dates, states and codes | Refines 014 and 016. An answer usually reaches a model provider. The assistant can start work and explain a reason without ever seeing a transaction. The owner looks at transactions locally. |
| 052 | Run a job in the background and let the assistant ask for its status | A call that lasts as long as the job could time out, and a lost connection would hide its result. The checkpoints of 048 let the next call continue. |
| 053 | One configuration file sets folders and policy | The assistant can only name a workspace. It cannot choose a folder, a retention mode or the rule for missing posting dates. Unknown settings and relative folders are refused, so a mistake cannot pass unnoticed. |
| 054 | Review on a local web page behind a password, apart from MCP | Refines 008. A page shows competing values side by side, which a terminal does badly. It is a separate command that listens only on this computer. The assistant has no tool that reaches it. axum, tower-http and tower-sessions handle requests, sessions and cross-site protection. maud escapes every value when it builds the HTML. |
| 055 | Bind a decision to the exact files and a revision, and check it before it is saved | Refines 010. An answer for one download never reaches another. An answer that does not add up is refused at once, and each saved one is verified again when the statement is processed. |
| 056 | The owner fills gaps and never overrides the PDF | Refines 033. Approving a contradiction would put unverified data in an export. A new download is safer than a click. |
| 057 | Verify a CSV alone with values the owner copies from the statement | Not every bank offers a PDF with each CSV. The balances still have to agree with the rows, so a missing or repeated row is noticed. |
| 058 | One password for the owner, hashed with Argon2id, and sessions in memory | There is one owner, so accounts would add nothing. A session ends after 15 minutes without use or when the program stops. |
| 059 | Categories are the owner's own list and stay local | A category belongs to one revision of a transaction and is Unknown until the owner chooses. OFX has no standard field for it, so it is not exported. |
| 060 | AI reads only a PDF without a CSV, and is mandatory there | Refines 004 and 024. A CSV has exact rows, so a model could only make them worse. A layout parser for PDFs alone would fail differently for every bank. |
| 061 | A model proposes text that is printed on the page, never numbers | Refines 007. Code reads the printed dates and amounts, then checks the balances and its own list of entries. An invented transaction has no place on the page. |
| 062 | Ask page by page and keep each answer | Refines 012. An outage costs one page. A kept answer is used until the owner asks for another, so the result does not change by itself. |
| 063 | One small HTTP client and three adapters for the models | ureq adds 15 packages. genai covers all three services but cannot set the context length of Ollama, which cuts long pages silently, and follows redirects. One client library for each service adds about 70. |
| 064 | Hide words before a page leaves for a cloud model | Refines 013. Only dates and a fixed list of statement words stay readable. An unknown word is hidden, so a gap in the list costs quality and not privacy. |
| 065 | A local model must be on a private address and must not forward | Ollama can run some models in the cloud under a local address. The address, the name and Ollama's own answer are checked, so `local` means that nothing leaves the network. |
| 066 | The owner matches unknown CSV columns, and AI only suggests | Refines 027 and 060. A name in another language cannot be guessed from a list. A wrong match still gives believable rows, so a person compares each column with an example before it is used. |
| 067 | Send only column names to a model, never a row | Refines 013 and 064. The names are enough to match them, and hiding them would leave nothing to match. This holds for the full-text setting too. |
| 068 | Suggest an earlier match again instead of using it silently | A bank can keep its column names and change what they hold. One look at each new file costs little, and the model is not asked again. |
| 069 | The owner can take back answers about a CSV until its statement is recorded | Refines 055. A wrong match can pass the first check and then disagree with the PDF. Without a way back, that file could never be read. |
| 070 | One process serves the review page and the assistant tools on a home server | Extends 016 and 018. Both share one open database and one running job, and the owner starts and updates one container. The local commands `mcp` and `review` stay as they are. |
| 071 | Leave encryption to a private network or a reverse proxy | Most home servers already have one, with a certificate that browsers trust. The program answers only to `localhost` and one configured HTTPS name, so a setup without encryption fails before a password is sent. |
| 072 | A random key for assistants over HTTP, no OAuth | Extends 016. There is one owner and no other user to tell apart. An assistant in the cloud needs OAuth and a public address, which a home server should not have. |
| 073 | Build the image from source, publish none | Refines 018. The repository is private and has no license yet. A published image belongs to the release stage. |
| 074 | Check dependencies with cargo-deny and the history with gitleaks in CI | Extends 019. Both are maintained tools with a clear answer. A new dependency needs a license from a short list. A known flaw in any of them fails the check, and so does a withdrawn version. |
| 075 | Release source code first, no ready-made program or image | Refines 018 and 073. A build for others has to carry the license texts of more than 250 libraries and needs a signature. Users build the image from a tag. |
| 076 | Count retention from the first export, and forget at the start of each job | Refines 049. A home server runs for months without opening its database again, and a repeated export should not keep data longer. |
| 077 | A file that cannot be read holds back only the PDF whose amounts it holds | Refines 039. The bytes of a damaged CSV still show most of its amounts. When they are more than half of the amounts on a PDF, that PDF waits. Every other statement goes on. |
| 078 | The owner confirms what the files cannot prove, one box for each question | Refines 056. Equal balances cannot show whether purchases are positive. The bank can repeat an ID, or the owner can mistype an account number. Each case blocks the statement until the owner ticks its own box. |
| 079 | A posting date counts only when the PDF prints it as one | Refines 041. Two date columns are easy to swap, and the balances still agree. Of two printed dates, the later one is the posting date. |
| 080 | List every file and row that no statement holds | A file that cannot be opened, or a CSV row outside every period, was easy to miss. The review page names them, and the assistant gets the two counts. |
| 081 | A model may decline one page without stopping the others | Refines 062. A page can be too long or a model can refuse it. That says nothing about the next file, unlike a wrong key. |
| 082 | Count fonts, notes and form fields before reading a PDF | The PDF library reads them in one step that cannot be stopped. A file of 1 MB took more than 3 minutes, and another one used 6 GB of memory. |
| 083 | Test the whole pipeline with made-up statements | proptest adds 3 packages, for tests only. It makes up statements, adds one mistake and checks that nothing is exported. A fixed seed gives the same statements on every run. |
| 084 | Name the project StatementProof, and keep bank automation in a repository of its own | Extends 003 and 020. The old name SyncEngine described both halves. This half reads files and needs no access to a bank. Automation needs a signed-in session and breaks whenever a website changes. A folder of files is all they share. |
| 085 | License the project under MIT or Apache-2.0, at the user's choice | Refines 073. Most Rust projects do this, so contributors know the terms. Apache-2.0 adds a patent grant, and every dependency fits. The copyright stays with the contributors. |

The first release targets credit card statements from any bank.
