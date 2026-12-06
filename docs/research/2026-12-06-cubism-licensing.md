# Can a free, open-source tool that ships no Live2D code read `.moc3` and convert it?

**Researched:** 2026-12-06 · **Feeds:** whether "a Cubism model converts into our format" becomes a product requirement, and whether to build a conversion plugin · **Verdict:** No licence term found binds a vendor who never accepts Live2D's agreements and never ships its code, so the requirement is not killed. The exposure sits with the end user, whose Editor EULA bars using Output Files with competing software. Enforceability is untested. Treat the import as a constrained, user-responsibility feature and do not make it load-bearing for the format.

Not legal advice. This reports what the documents say and what other projects did. Every licence text below was read through a fetch-and-summarise tool, so quotes are as the tool returned them. Read the originals before relying on a wording.

## Verdict

**1. Nothing found prohibits reading `.moc3` as a file format.** None of the Live2D agreements read (Editor, Proprietary Software, Open Software) has a clause about file formats, interoperability or independent parsers. Each says so only by silence: the fetch reports no clause on file formats. The anti-reverse-engineering clauses are about the *Software's source code*. The `.moc3` is an "Output File", a defined term, not part of "the Software".

**2. Those agreements bind only people who accepted them.** A tool vendor who never installs the Editor or SDK, ships none of it, and reads files from the specification or from black-box analysis of file bytes has not entered the contract. The SDK Release (publication) licence is triggered by "releasing your content" built with the SDK. A converter embeds no SDK, so it does not apply. This is my reading of how contracts work. Whether Live2D would argue otherwise is not documented anywhere I found.

**3. The real constraint is on the user, in the Editor EULA §5.1.9.** An end user who has the Editor and produced the model has agreed that they "may not use the Output File with software(s) or middleware(s) that compete with" Live2D's products, or that could compete with them. A free rigging toolkit is plausibly competing software. This does not stop us reading the file. It means a user converting their own Cubism model into a competing editor is arguably in breach of their own contract. Ayatsuri2D's README names exactly this as its motivation: Live2D's licence "restricts using **your own exported files** with competing software." Whether the clause is enforceable, and against whom, is untested in anything I found.

**4. The strongest empirical evidence is that other open-source tools do this openly.** Several read `.moc3` and/or `.cmo3`, publicly on GitHub or GitLab, with clean-room and non-affiliation statements. I found no takedown directed at any of them. Duration unchallenged could not be established for any of them, because none of the pages I could read gave a first-commit date. The weakest part of this finding is that most of these projects look recent.

**5. The one documented Live2D enforcement action is about circumvention, not parsing.** GitHub's DMCA log records a May 2024 notice from Live2D Inc. against a repository described as a crack of Cubism, and an August 2024 notice concerning licensing-key tools. This is search-snippet level, not read in full.

**6. Inochi2D is not a precedent in either direction.** Its official FAQ gives a technical reason, not a legal one, for not importing Live2D models. I found no statement that it declined for legal reasons, and no legal correspondence.

## Evidence

### Live2D's terms

Every agreement below is governed by Japanese law, with the Tokyo District Court as exclusive first-instance forum, and the Japanese text prevails over the English translation (Proprietary §15.1/15.3; Open §14.1/14.2; Editor §15.1/15.3). So the English quotes below are translations.

- **Editor Software Licence Agreement.** <https://www.live2d.com/eula/live2D-editor-software-license-agreement_en.html>, fetched 2026-12-06.
  - §5.1.2: "The Customer may not reverse engineer, decompile, disassemble, or otherwise attempt to discover the source code of the Software." Exception only for the customer's own modifications. Directed at the Software.
  - §5.1.9: "The Customer may not use the Output File with software(s) or middleware(s) that compete with" Live2D's software or products. **This is the clause that matters to the user.** The fetch tool truncated the quote, so confirm the full sentence.
  - §1.8: Output File is defined only as "an output file the Customer creates with the Software."
  - §2.1.4: Output Files "may only be used within the usage as set forth in the applicable License Type." Output-file usage varies by licence type (for example, FREE for small-scale users is "irrespective of commercial or Non-commercial purposes").
  - §4.1/4.2: Live2D owns the Software. "Any rights not expressly granted shall be vested in Live2D." **The Editor EULA does not expressly assign Output File ownership to either party.** The fetch found no clause on it. The Proprietary agreement, below, does assign it.
- **Proprietary Software Licence Agreement** (the SDK and Core terms). <https://www.live2d.com/eula/live2d-proprietary-software-license-agreement_en.html>, fetched 2026-12-06.
  - §6.4: "The Customer may not reverse engineer, decompile, disassemble, or otherwise attempt to discover the Source Code." §6.1: may not "modify, port, adapt, or translate the Software".
  - §4.2: "The Customer owns the title, copyright, and other intellectual property rights in the Derivative Work." Live2D keeps the Software.
  - No clause on file formats or analysis.
- **Open Software Licence Agreement** (the sample frameworks). <https://www.live2d.com/eula/live2d-open-software-license-agreement_en.html>, fetched 2026-12-06.
  - §5.1: may not "modify, port, adapt, or translate the Software". §1.4 defines Derivative Work as "application, animation, or any work developed through using all or any part of the Software". §4.2 gives the customer ownership of the Derivative Work. No reverse-engineering clause, no file-format clause.
- **SDK release licence page.** <https://www.live2d.com/en/sdk/license/>, fetched 2026-12-06. Licence "only required upon releasing your content." Free for development. Individuals and small businesses are exempt, except for "Expandable Applications", which include VTuber tracking software and need a special agreement. Says nothing on reverse engineering, formats or third-party tools. **If we ever embedded Cubism Core to render imported models, this page is where we would land. We do not, and should not.**
- **Live2D staff on `.moc3`.** Live2D Support, September 2021: "A moc3 files can only be used for Cubism Viewer and embedding." <https://community.live2d.com/discussion/comment/2242>. This is a support answer, not a contract term. A search-result summary of another staff reply says the Editor does not open moc/moc3 "to prevent unauthorized use of other peoples' work". I did not verify that wording in the thread. It is a statement of product intent, not a licence term.
- **Terms silent on the point:** none of the agreements says anything about independent parsers or the file format itself. This is the "the terms do not address this" answer.

### Does the model file's copyright matter?

- Proprietary and Open agreements: the customer owns the Derivative Work, so a rigger's `.cmo3`/`.moc3` made under those is theirs.
- Editor EULA: silent on ownership of Output Files, and it restricts how they are used (§2.1.4, §5.1.9). So Live2D claims no ownership, but does claim contractual control over use.
- Separately, the **artwork** inside a model belongs to the illustrator, who is often a different person from the rigger. A converter does not change that, and Ayatsuri2D says as much about its own media. Sample models carry their own licences, such as the Free Material Licence.

### Comparable projects

| Project | What it does | Legal posture it states | Challenged? |
|---|---|---|---|
| **Ayatsuri2D**, <https://github.com/Ayatsuri2D/ayatsuri_2d>, <https://ayatsuri-2d.org/live2d-alternative/> | Editor, GPL-3.0, with MIT runtime. Opens `.cmo3` and exported `.moc3`, and exports `.moc3` v3.0 to 5.3. Stated goal is Cubism parity. 0.6.3 in November 2026 per its site. | "independent, clean-room project, not a clone and not affiliated with Live2D Inc." "No Live2D software has been installed, no Live2D binary disassembled" and "no contributor has accepted a Live2D licence agreement." "Please do not contact Live2D about it." | None found. **Start date not found**, so duration is unknown. |
| **umamo**, <https://github.com/future2d/umamo> | Rigging editor, GPLv3. Imports and exports CMO3 and MOC3, claimed byte-for-byte on CMO3. | "clean-room reimplementation built from black-box observation of file outputs and independently produced documentation." Contributors must affirm no exposure to Live2D source or decompiled binaries. | None found. Date unknown. |
| **MINT**, <https://github.com/InsanityLabs/MINT_Moc3_INochi_Translator> | Reads `.moc3`, writes PSD, `.cmo3` and Inochi2D `.inx`. PolyForm Noncommercial. | "It does not use any code from Live2D." For models you own or have permission to decompile. "We are not lawyers." | None found. Date unknown. |
| **D2Evil**, <https://github.com/UlyssesWu/D2Evil> | Parsers for `.moc`. A `.moc3` parser is described as unreleased. | Not affiliated, uses no Live2D code. | None found. Date unknown. |
| **moc3ingbird / OpenL2D**, <https://github.com/OpenL2D/moc3ingbird> | An ImHex pattern for the `.moc3` structure, plus a crash-exploit model. | Not read in full. The fetch was refused by a safeguard. The README is described in search results as saying Cubism Core is the only widespread `.moc3` reader. | None found. |
| **Inochi2D / Inochi Creator** | No Live2D import. Imports PSD. | FAQ: "Inochi2D is an entirely new open format that is on a fundamental level incompatible with Live2D", so models "will have to be re-rigged". <https://docs.inochi2d.com/en/latest/inochi2d/faq.html>. No legal reason given. | n/a |

Findings on Ayatsuri2D, since the owner asked:
- It exists. It was found by a lead from search results, not from the owner's name alone.
- It **reads `.moc3` directly** (the `openmoc3` crate, MIT, "derives in part from PurismCore, which is also MIT", per `LICENSING.md`) and `.cmo3`.
- Format knowledge comes from, per `docs/provenance.md`: Live2D's published specifications (the JSON sidecar formats and the standard parameter list), permissively licensed community work (the OpenL2D pattern, Sakura Motion's MIT PurismCore), and "independent analysis of model files obtained under their creators' terms". Its dated analysis record was not on the page I read. I could not retrieve it.
- It states a legal *reason for existing* but no legal justification for parsing. It does not say a reverse-engineering exception applies. It also says that two widely used implementations "derive from decompiling the vendor's exporter", so projects built on them "cannot be vendored by anyone with a legal department". That is a provenance concern. It matters to us, because our licence is permissive and we want to vendor cleanly.
- **Open tension in its own claims:** the README says no contributor has accepted a Live2D agreement, while the project's goal is opening Cubism files. That is consistent only because format analysis used files, not the Editor. It is a claim I could not check.

### Other enforcement evidence

- GitHub DMCA log: Live2D notices in May 2024 (a Cubism crack, where GitHub found no valid anti-circumvention claim but other valid copyright claims) and August 2024 (licensing-key tools). <https://git.randommeaninglesscharacters.com/github/dmca/commit/e3937644aebac8e96e15f64021caaa63fb8d654f>, <https://git.randommeaninglesscharacters.com/github/dmca/commit/e0c18edc5579ab58dd6d2ef0e91e9a7dc4462910>. Read via search summary only. The target repositories were not identified.
- No takedown, legal letter or maintainer statement of contact with Live2D was found for any parser or converter above. That is absence of evidence from a limited search, not proof.

### Jurisdiction

- The agreements are under Japanese law, with Tokyo District Court exclusive. Contract terms bind only accepting parties, as in verdict item 2.
- Search found a practitioner view that reverse engineering of a lawfully acquired product is "generally not considered unlawful in Japan" (citing Patent Act Art. 69(1) and Copyright Act Art. 30-4). It also found academic and government material treating software reverse engineering as an open issue, because it involves copying. Art. 30-4 commentary flags an "override problem": whether contract terms can restrict what copyright law permits. **I found no resolution of that for reverse engineering.** Sources: <https://gpg-pdf.chambers.com/Intellectual-Property-2026/169/>, <https://www.bunka.go.jp/seisaku/bunkashingikai/chosakuken/hosei/h20_07/shiryo_1.html>.
- Contested and unresolved. Do not assume an EU-style interoperability exception (Software Directive Art. 6) applies, and do not assume a US exception either (DMCA §1201(f) is about circumvention, and fair use is case-by-case). Which law applies to a given user is unknown.

## What would change this

- **Live2D contacts any of the projects above, or issues a takedown against a parser or converter.** That would turn "unchallenged" into "challenged" and warrants stopping. Re-check the GitHub DMCA log for "live2d" before committing to build.
- **Ayatsuri2D's `docs/provenance.md` dated analysis record, or its first-commit date.** If it has run unchallenged for years, the empirical case strengthens. I could not obtain either. Read the repository history directly, which a fetch tool could not do.
- **The full text of §5.1.9 in the Japanese original.** Whether "compete" reaches a free rigging tool is the decisive term for users. A lawyer reading the Japanese would be better than my English-translation reading.
- **Whether Live2D publishes a specification of `.moc3`.** I found none. The docs describe it only as the embedded-use export. If one appears, the clean-room question mostly disappears.
- **Not checked:** the Cubism Core binary licence for Core-specific restrictions, whether the `.moc3` consistency-checker documentation says anything about third-party readers, and any Live2D statement on Ayatsuri2D specifically.

## Rejected options

- **Embed or link Cubism Core to read or render models.** Rejected. It pulls in the Proprietary licence and the release licence, and VTuber tracking software is an "Expandable Application" needing a special agreement. It also breaks the "no proprietary dependencies" constraint.
- **Treat "no import from Cubism" as the safe default on legal grounds alone.** Rejected as unsupported. No term found restricts reading the format, and no comparable project has been stopped. Declining is still a legitimate product choice, and Inochi2D's reason for it was technical.
- **Derive format knowledge by decompiling the Editor, Core or SDK.** Rejected. That is what §5.1.2 and §6.4 prohibit, and it is what Ayatsuri2D says makes other projects unvendorable. Any work must stay on published specs, permissively licensed community work, and analysis of files.
- **Vendor or port the code of existing converters (D2Evil, MINT, moc2cmo).** Rejected as a default. Licences are CC BY-NC-SA and PolyForm Noncommercial, incompatible with MIT OR Apache-2.0, and Ayatsuri2D's provenance note questions the origin of some of them. `openmoc3` is MIT but "derives in part" from PurismCore. Its provenance would need checking before any reuse.
- **Rely on Inochi2D as precedent.** Rejected. It never attempted import, so it shows nothing about risk.
