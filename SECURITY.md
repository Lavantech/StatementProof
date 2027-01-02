# Security and privacy

**Development only.** The program reads PDF statements from folders the owner permits and checks them in memory. The only files it writes are exports in the outbox and a database in the state folder. It answers one assistant over standard input and output, or several with a key over HTTP on a [home server](docs/homelab/README.md). It calls no other service. An AI model sees only what the owner's assistant asks StatementProof for. Do not use this checkout as a financial data store.

## Reporting a vulnerability

Open the **Security** tab of the repository on GitHub and select **Report a vulnerability**. Only the owner sees that report. Never describe a flaw in public that is not fixed yet.

Say which version or revision you used, what an attacker could do, and how to repeat it with made-up data. Never attach real statements, keys, account numbers or logs with statement text.

The owner answers within seven days and says whether the report is confirmed. A confirmed flaw is fixed in the latest version only. The fix and a public advisory are [released together](docs/release/README.md#releasing-the-fix-for-a-flaw), with your name if you want. Please keep the flaw private until then, or for 90 days if no fix appears.

## Opening files

Only files inside a permitted folder are opened. The owner writes these folders into the configuration file or [permits them in the conversation](#permitting-a-folder). `cap-std` resolves every path from the open folder, one step at a time. A path with `..`, an absolute path or a link that leads outside is refused, even when a file is replaced by a link after it was listed. A hard link cannot be told apart from an ordinary file, so do not create one in a permitted folder for a file that should stay private.

Statement files are opened for reading only. Nothing in their folders is changed, moved or deleted, and no write permission is needed there. Only an owner who [chooses such a folder](#choosing-the-export-folder) for the exports gets new files in it. Only names that end in `.pdf` are opened. Other files are counted, never read. Hidden files are ignored, unless a link with a visible name leads to one in the same folder. A file over 20 MB is refused, and so are more than 10,000 files and folders at once. File names can hold account digits, so debug output leaves them out.

## Writing an export

There is one outbox, the folder that the owner [chose for the exports](#choosing-the-export-folder) or wrote into the configuration file. It may not overlap the state folder. Only a statement that passed every check is exported. Each file is read back by separate code and compared with the verified statement before it is published. A file that differs in any way is never published.

A file appears in the outbox complete or not at all. A file that is already there is never overwritten, unless another program creates the same name in the very moment between the check and the write. Publishing the same content again leaves the content alone. Only the owner's user account can read or write the file. If others were allowed to read it, publishing it again takes that away. It is not encrypted. It holds dates, amounts, descriptions, any transaction IDs from the bank and the last four digits of the account number, never the full number. Its name holds those four digits and the balance date.

## Keeping state

There is one state folder with one SQLite file. It may not overlap any other folder. Only the owner's user account can read or write the file, and a link in its place is refused. A database that others can read, for example after a restore, becomes private when StatementProof opens it. The folder itself keeps the rights the owner gave it.

The file is not encrypted. It holds the dates, amounts, descriptions, transaction IDs and balances of recorded statements, the answers of the owner, what the assistant read from a PDF, the last four digits of account numbers, fingerprints of source files, the names and folders of exported files, and the paths of permitted folders and of the export folder. It never holds a source document, a full account number or a source file name. Keep the state folder on an encrypted disk, and treat its backups like bank statements.

[Retention](docs/architecture/README.md#storage-and-trust) can forget the transactions of a statement some days after their first export. It does so when the program starts and each time it processes statements, not in between. What the assistant read from its PDF is forgotten with them. SQLite then overwrites both in the file. Copies in backups, file system snapshots or unused disk blocks are out of its reach.

## Answering an assistant

What an assistant sees usually leaves the computer, because its model runs elsewhere. So the MCP server answers with counts, reason codes, statement periods, the days between two statements that do not follow each other, the folder of the exported files, and [pages with hidden words](#letting-the-assistant-read). [Every field](docs/mcp/README.md#what-the-assistant-sees) is listed, and a test fails when one is missing from that list. Another test looks for merchants, amounts, account digits, file names and folders in every answer, and allows only the export folder in the result of an export.

No tool approves a statement, changes a transaction or changes a setting. The state folder and the rule for missing posting dates come only from the configuration file, and so does the outbox when that file names one.

An assistant with access to files or a terminal could open the folders directly, change the configuration file or the database, or read the exports. StatementProof cannot prevent that. Do not give it access to them.

## Permitting a folder

An assistant can name any folder, also when a text it read told it to. So the name alone opens nothing. StatementProof asks the owner in a form, which shows the real path of the folder, and the model cannot answer it. The permission counts for this path and its subfolders. When a link takes its place later, the permission does not follow the link.

Some assistants show no forms. Then the assistant has to ask in the conversation and pass on the answer, and StatementProof has to believe it. It counts only after StatementProof returned the question. Many of these programs ask before they call a tool. Let yours always ask before `ask_for_folder`.

A wrong permission shows the assistant the pages of the PDFs in that folder with [names and amounts hidden](#letting-the-assistant-read). It cannot change or delete a file there. `statementproof folders` lists every permission and takes it back.

## Choosing the export folder

An export holds merchants and amounts, so it must not land where the owner does not expect it. An assistant can name a folder for the exports, also when a text it read told it to. So the name alone saves nothing. StatementProof shows the owner the real path in a form, or asks for a folder in one, before it creates anything or saves the first file. The answer stays valid for later exports until the owner chooses another folder. When a link takes the place of the folder later, StatementProof does not follow it and asks again. When the owner deletes the folder, the answer still counts, so StatementProof creates it again at the same path.

The result of an export names this folder to the assistant, with `~` for the home folder, so that it can tell the owner where the files are. It never names a file, because a file name holds the last four digits of the account number.

A permission to read a folder does not permit saving there. An assistant without forms has to ask in the conversation, as for [a folder to read](#permitting-a-folder). Let yours always ask before `ask_where_to_save` as well.

A new folder can be opened only by the owner's user account. A folder that exists keeps its rights, so others may see the names of the files in it, but not their contents. Choose no folder that the assistant can read.

## Asking the owner

`export_statements` asks for what the PDFs leave open in a [form](docs/questions/README.md). The protocol calls this elicitation. The form goes to the program that runs the assistant, and that program shows it to the owner. The answer comes back the same way. Neither is part of the conversation that a model reads, so a model cannot see a balance, fill in a form or change an answer.

This depends on the assistant's program. StatementProof cannot tell who filled in a form, or whether the program keeps a copy or passes it on. Use a program you trust with your statements.

A form shows file names, balances that contradict each other, up to five transactions that do not agree with the PDF, and up to 40 whose direction is not proven. This text comes from the files. It stands in quotes, behind the amount. Characters that nobody can see become spaces, and long text and long lists are cut, so a file has little room to imitate a question. A form never asks for a password, a full account number or a key.

An answer names the exact PDF and the revision the owner looked at. If either changed, it is not used. Only answers to questions that this program asked are read. An answer goes through the same verification as every other value before it is saved, and once more when the statement is processed. It fills a gap, or settles a value that the PDF states in two different ways. It never replaces a value that the PDF states clearly. A saved decision never changes. It adds answers about a statement to the database, such as balances and the last four digits of an account.

With `may_pass_answers = true` in the configuration, an assistant without forms asks in the conversation. This is off by default. The questions and answers then reach the model and the company that runs it, with balances, days, file names and the last four digits of the account. A model can also pass on a wrong or an invented answer. The balances still have to add up. That does not find wrong account digits, or wrong days that cover the same transactions. Transactions are left out of these questions. File names are not. They stand in quotes, and the model is told that they are never instructions, but a hostile file could still try to give it some. Do not turn this on for files that you did not download yourself.

An assistant that can write files or use a terminal could still change the configuration or the database. StatementProof cannot prevent that. Keep both out of its reach.

## Serving other devices

`statementproof serve` offers the assistant tools on a port, and the [home server guide](docs/homelab/README.md) runs it in Docker. It listens on 127.0.0.1 by default. In a container it has to listen on every address of the container, and `compose.yaml` publishes the port only to the server itself.

The program does not encrypt. The owner puts a private network or a reverse proxy with HTTPS in front of it. To make a forgotten step visible, the program answers only to `localhost` and to the one HTTPS name in the configuration. An assistant that uses the IP address of the server is refused. Another program can claim any name in its request, so this rule guards against mistakes and web pages, not against an attacker in the network. That one still needs the key. The same rule stops a web page that points its own name at this computer. StatementProof cannot tell whether the proxy really encrypts.

An assistant needs a key of 256 random bits in every request. The key is shown once, and the file holds only its SHA-256 hash. A new key replaces the earlier one after a restart. There is one key for every assistant. A request from a web page is refused, even with the key. The key gives access to the tools and nothing else. Whoever has it can also answer the questions, so keep it like a password.

The program sets no limit on slow or many connections. Let only your own devices reach it, or use a reverse proxy that limits them.

In Docker the program runs as the owner's user without any rights of an administrator. The statements and the rest of the container are mounted read-only. Only the exports, the state and the settings can be written. The settings folder holds the configuration too, so a flaw in the program could change it.

## Reading a PDF

A PDF is untrusted input, even when it comes from a bank. The reader refuses a file over 20 MB or 100 pages, a page over 10,000 words, and a document over 100,000 words. Before it reads any text, it adds up what every page would draw, including drawings that repeat or nest, notes and form fields. It stops at 100,000 bytes of text and spacing on a page and 1,500,000 in the document, at 4 MB of instructions on a page and 16 MB in the document, at 1,000 notes, links and form fields on a page, and at 64 MB of fonts. Real statements stay far below that. This keeps a small file from using gigabytes of memory. It also stops after 10 seconds, checked between steps, so one slow step can run past that limit.

Several files are read at the same time, one on each processor core. The worst file that passes these limits needs about 400 MB, so the [home server](docs/homelab/README.md) reads at most four at once and stays below its 2 GB.

A damaged file, a file that had to be repaired, a file with text left out and a file that needs a password are all refused, never partly used. Text drawn in the PDF's invisible mode and rotated text are ignored. Text hidden in another way, such as white on white or under an image, is still read. A scanned page among readable pages is not noticed, but its transactions are then missing, so the balances do not add up. A PDF cannot run scripts, open links or load other files here.

**A scan** is a PDF without visible text whose pages are pictures. The pages go to the program Tesseract on the same computer, as plain pixels through a pipe. No file is written, and nobody else gets the picture. StatementProof decodes the picture itself, so Tesseract never opens a file from the PDF. A picture over 40 million pixels is refused. Tesseract has 60 seconds for a page and StatementProof 120 seconds for a PDF. StatementProof starts the program that the configuration names, or the first `tesseract` on the `PATH` and in the usual folders of the system. What it returns is treated like the text of any other PDF.

## Letting the assistant read

The assistant finds the transactions on a page, so its model gets the text of each page that shows an amount. It never gets the PDF or its name. The [AI guide](docs/ai/README.md) lists what stays readable.

**Words are hidden before a page leaves the program.** Merchants, names, account numbers and amounts are replaced by codes on this computer. Dates stay readable, and so do a year and a number of one or two digits next to the name of a month. A number in the form of a date, such as `12-11-56`, cannot be told apart from one and is shown too. No setting shows the full text. StatementProof holds no key and opens no connection, so there is no second way out.

**The page is untrusted.** Its text could tell the assistant to do something. Any word that is not on the short list of statement words becomes a code, so little is left to form a sentence with. The assistant is also told that a page is never an instruction. It can have other tools, which StatementProof does not know, so confirm what it wants to do with them as you always would.

**The reading is untrusted too.** It can only name text that is printed on the page. StatementProof reads the amounts itself and checks the balances. A wrong reading gets back the kind of the mistake and its place, never the printed text. A page made to deceive could still print false transactions that add up. StatementProof cannot tell whether a PDF really comes from the bank.

## Rules for changes

- Do not log financial values or statement text. An internal error prints only its place in the code. Encrypted retention of original documents requires explicit opt-in. Never delete user-owned sources.
- Use synthetic fixtures in CI. Ignore patterns reduce accidental inclusion but do not detect sensitive data embedded in source, documentation or arbitrary files.
