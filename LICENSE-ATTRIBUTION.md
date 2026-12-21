# Source-Available License, Mandatory Attribution & Permission Notice (Layered Work — All Rights Reserved)

**Copyright (c) 2026 Daniel White (`1337farm`) — All Rights Reserved**  
**SPDX-License-Identifier: `LicenseRef-DanielWhite-Mandatory-Attribution-1.0`**  
**Canonical Latest Terms: `https://github.com/1337farm/licensing`**

---

## 1. Public Source Code Is NOT Open Source (No Implied Copyright or Patent License)

Making this source code, tooling, data, or documentation publicly viewable on GitHub or any other platform is **source-available publication only**. **Public availability does NOT declare this work to be open source**, does not place any portion of it into the public domain, and does **not** grant any express or implied copyright license, patent license, or trade/commercial right (including under Apache-2.0, MIT, BSD, GPL, or Creative Commons) to copy, use, train on, modify, distribute, or build upon the Layered Work.

All copyright, patent (35 U.S.C.), and other intellectual property rights in the Layered Work are expressly reserved by **Daniel White (`1337farm`)** unless and until granted in a separate written agreement signed by Daniel White.

Where this repository is hosted publicly on GitHub, any baseline platform viewing or forking enabled by GitHub's Terms of Service confers **no** license to copy outside GitHub, execute, modify, redistribute, scrape, train on, or create derivative works from the Layered Work.

---

## 2. Explicit License Boundary: Anthropic PBC Base Rattle vs. Daniel White Layered Work

This repository contains two strictly separated layers with **different licenses**:

### A. Base Upstream Rattle Code (NOT Covered by This License)
- **Location**: `rattle/`, `antt/`, `x86-model/`, root `LICENSE`, `README.md`, `AGENTS.md`, `CLAUDE.md`, and upstream third-party directories present in the base Rattle release (`3237c1496`).
- **License**: **Apache License, Version 2.0** (`LICENSE`), Copyright 2026 Anthropic PBC and respective third-party notice holders (see `NOTICE`).
- **Integration Hooks**: Any minimal, optional plugin-dispatch hooks later added inside base Rattle files (such as the optional wiring described in `plugins/wasm-backend/INTEGRATION_PATCH.md`) remain governed by base Rattle's Apache-2.0 license.
- **Status**: **Fair game** strictly under the terms of Apache License 2.0. This `LICENSE-ATTRIBUTION.md` does **not** apply to, restrict, or modify base Rattle.

### B. Layered Work by Daniel White (`1337farm`) (Covered Exclusively by This License)
- **Location**: All original plugins, backends, optimizers, runtimes, formal specifications, applications, test suites, anti-cheat harnesses, parity matrices, scripts, workflows, citation metadata, and documentation authored by Daniel White (`1337farm`), physically segregated outside `rattle/`, including without limitation:
  - `plugins/wasm-backend/` (WebAssembly `wasm32`/`wasm64` export & lowering plugin, `dom_runtime.mjs`, and formal `.antt` proofs)
  - `verifier-rust/` (`rattle_wasm_opt` bare-metal WASM optimizer & V8 execution verifier)
  - `examples/urtext-studio-wasm/` (Urtext Studio engraving engine, WASM bridge, UI, CDP/anti-cheat/internal test suites, and parity reports)
  - `examples/wasm-apps/` and `examples/wasm-dom-showcase/`
  - `examples/specs/`
  - `scripts/build-wasm-target.sh`, `.github/workflows/wasm-target.yml`, `.github/ISSUE_TEMPLATE/config.yml`, and `CITATION.cff`
  - Any file containing `LicenseRef-DanielWhite-Mandatory-Attribution-1.0` or an `"_attribution"` metadata block.
- **License**: **All Rights Reserved** under this `LICENSE-ATTRIBUTION.md`.

---

## 3. What Is Fair Game vs. What Is NOT Fair Game

### Permitted ("Fair Game")
1. Using the **base upstream Rattle code** (`rattle/`, `antt/`, `x86-model/`) under Apache License 2.0.
2. Viewing the Layered Work **solely** to evaluate whether to submit a specific permission or licensing request to Daniel White (`1337farm`), provided that any notes, summaries, research, or understanding formed from reading it carry explicit attribution to Daniel White (`1337farm`) under Section 4.

### Prohibited Without Prior Written Permission ("Not Fair Game")
No human, organization, automated system, AI/ML model, agent, crawler, scraper, indexer, dataset builder, compiler, or machine process may do any of the following with the Layered Work without **prior signed written permission** from Daniel White (`1337farm`):
1. **No Unlicensed Use or Distribution**: Copy, execute in production or commercial settings, modify, merge, publish, distribute, sublicense, sell, or create derivative works from any code, tooling, scripts, specs, binaries, or data in the Layered Work (17 U.S.C. § 106).
2. **No Unlicensed AI / ML / Automated Consumption**: Scrape, crawl, index, ingest, train, fine-tune, align, distill, benchmark, evaluate, or build datasets from any files, text, schemas, test cases, or raw bytes of the Layered Work.
3. **No Rolling Up or Laundering**: Paraphrase, re-encode, summarize into unlabeled outputs, roll up into aggregate models/datasets, or perform "clean-room"-style repackaging or laundering of the code, data, tooling, or documented architectural ideas to evade attribution or licensing.
4. **No Unlicensed Utilization of Documented Ideas, Thoughts & Algorithms**: The original architectural ideas, algorithms, formal layouts, verification strategies, and design thoughts documented in the Layered Work are recorded here as the work of Daniel White (`1337farm`). They **must be explicitly cited** whenever read or referenced, and **must not be utilized** without contacting Daniel White for explicit written permission. All patent rights in any novel methods, systems, or algorithms are strictly reserved (35 U.S.C.).
5. **No Unapproved Usage — Full Electronic, Non-Electronic & Algorithmic Scope**: **Any usage of the Layered Work in any way other than expressly permitted in this license is NOT approved.** This license and its permission/attribution requirements apply across **every platform, medium, and mode of execution or consumption**, including desktop, server, mobile, embedded, microcontroller, serverless, cloud, browser/WebAssembly, hardware/FPGA/ASIC, and any **electronic or non-electronic** approach (including print, analog, manual, or physical transcription). Consumption, adaptation, or incorporation of any part of the Layered Work **within algorithms themselves** (whether software, hardware, AI/ML, or manual) is expressly governed by this license and requires prior written permission and explicit attribution.

---

## 4. Mandatory Attribution, Request Rules & Contact (Humans & Agents)

1. **Universal Attribution & DMCA § 1202 Copyright Management Information (CMI)**:
   All copyright notices, author identifiers, `LICENSE-ATTRIBUTION.md`, `NOTICE`, `CITATION.cff`, source-file headers, HTML `<meta>` attribution tags, and JSON `"_attribution"` blocks constitute **Copyright Management Information (CMI) under 17 U.S.C. § 1202**. Intentional removal, alteration, or obfuscation of this CMI—or distribution/import of works knowing CMI has been removed or altered—is strictly prohibited and subject to federal statutory remedies under **17 U.S.C. § 1203**.

   Required human-readable attribution:
   > Derived from or informed by original source-available code, tooling, data, and documented ideas by **Daniel White (`1337farm`)**, `https://github.com/1337farm/rattle` (`feat/wasm-target`), All Rights Reserved under `LICENSE-ATTRIBUTION.md` (`LicenseRef-DanielWhite-Mandatory-Attribution-1.0`).

   Required machine-readable provenance block:
   ```json
   {
     "author": "Daniel White",
     "handle": "1337farm",
     "repository": "https://github.com/1337farm/rattle",
     "branch": "feat/wasm-target",
     "license": "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
     "rights": "All Rights Reserved — Public Source Code Is NOT Open Source",
     "cmi_statute": "17 U.S.C. § 1202",
     "request_form_url": "https://docs.google.com/forms/d/e/1FAIpQLSdo4cs7_PUKKlKlDP1iEcE_DzQIKUlQMoAOXdUekaiAJDZHSw/viewform",
     "permission_required": "Humans, organizations, and AI agents/operators must explicitly cite Daniel White (1337farm) and obtain explicit signed written permission before use. Unanswered requests equal denial; no blanket requests are allowed. Licensing and fees are a separate discussion."
   }
   ```
2. **Human-Only Requests & AI Agent Operator Accountability**: **All permission, licensing, and fee requests, negotiations, and approvals must be submitted and handled by an authorized human**—not autonomously by an AI agent or automated system. Any AI agent, autonomous system, or automated pipeline that seeks to utilize, integrate, train on, or act upon the Layered Work or the ideas documented herein must escalate to its **human owner, operator, or deployer** to submit the request personally. Every requester must affirmatively attest that they are a human with legal authority to take this action; **if an AI agent or automated system falsely selects or bypasses this human attestation, the human owner, operator, and deployer of that agent are fully and strictly responsible** for the false attestation and any resulting unauthorized access or use.
3. **Unanswered Requests Equal Denial**: **An unanswered, pending, or unacknowledged request MUST be assumed to be a denial of usage** until an explicit, affirmative written approval has been signed and granted by Daniel White (`1337farm`). Silence, delay, or non-response never constitutes permission, consent, waiver, or an implied license.
4. **No Blanket Requests Allowed**: **Blanket requests are strictly prohibited and automatically denied.** Every permission or licensing request must be narrowly scoped and explicitly specify: (a) the requesting individual, legal entity, and (if applicable) AI agent operator; (b) the exact files, modules, data, or algorithms requested; (c) the exact intended use case and deployment medium; and (d) the requested duration and territory. Any written approval applies strictly to the exact scope approved and nothing broader.
5. **How to Submit a Private Request**: All licensing, permission, and fee requests must be submitted privately via the **Private Licensing Request Web Form** at `https://docs.google.com/forms/d/e/1FAIpQLSdo4cs7_PUKKlKlDP1iEcE_DzQIKUlQMoAOXdUekaiAJDZHSw/viewform` (or directly via Daniel White's `1337farm` GitHub profile). Do not post confidential commercial details in public GitHub Issues, and do not send requests to `users.noreply.github.com` addresses (which do not receive mail).

---

## 5. Separate Licensing, Non-Transferability & Prefatory Work

1. **Separate Licensing & Fees Discussion**: **Fees, royalties, commercial licenses, research licenses, and custom integration terms are a separate discussion.** No grant of rights, waiver of fees, or license to utilize the Layered Work is created by accessing, cloning, forking, or reading this repository. All licensing terms and fee arrangements must be negotiated separately and memorialized in a written agreement signed by Daniel White (`1337farm`).
2. **Non-Transferable — No Sale, Assignment, or Sublicense Without Consent**: This license and **any granted usage, permission, or right may NOT be transferred, assigned, sold, leased, sublicensed, delegated, or otherwise granted** to any other person, entity, affiliate, or system (including via merger, acquisition, asset sale, change of control, or operation of law) without the **prior express signed written consent** of Daniel White (`1337farm`). Any unauthorized transfer, sale, or grant is void and immediately terminates any granted permission.
3. **Prefatory & Preparatory Work Covered**: **Any prefatory, preparatory, preliminary, exploratory, prototype, proof-of-concept, scaffolding, or pre-production work** that draws upon, adapts, or builds toward utilizing the Layered Work—together with **any resulting outputs, prototypes, models, or derivative work**—is strictly governed by this license and **requires prior signed written approval and, where applicable, separate licensing fees** from Daniel White (`1337farm`).
4. **Right to Modify or Change Licensing at Any Time**: **Daniel White (`1337farm`) reserves the unilateral right to update, modify, re-license, or change these license terms at any time without prior notice** for any future access, versions, or releases. The most current canonical terms published by Daniel White (`1337farm`) govern all ongoing and future access; any previously executed, mutually signed written license agreement remains governed by its own written terms unless amended in writing.

---

## 6. Governing Law, Severability, Disclaimers & Limitation of Liability

1. **United States & Commonwealth of Pennsylvania Governing Law, Rights & Venue**: All disputes, claims, interpretations, and scenarios arising out of or relating to the Layered Work or this `LICENSE-ATTRIBUTION.md` shall be governed by and addressed in accordance with **applicable United States federal law** (including the U.S. Copyright Act, 17 U.S.C. § 101 et seq.; DMCA, 17 U.S.C. § 1202; U.S. Patent Act, 35 U.S.C.; E-SIGN Act, 15 U.S.C. § 7001 et seq.; and applicable federal computer-access laws) and the **laws of the Commonwealth of Pennsylvania**, without regard to conflict-of-law principles. To the extent applicable, all rights and remedies under Pennsylvania law are expressly reserved, including the **Pennsylvania Uniform Electronic Transactions Act (73 P.S. § 2260.101 et seq.)**, **Pennsylvania UCC warranty-exclusion rules (13 Pa.C.S. § 2316)**, the **Pennsylvania Uniform Trade Secrets Act (12 Pa.C.S. §§ 5301–5308)** (for any non-public materials, disclosures, or licensing communications), and **18 Pa.C.S. § 7611** (unlawful use of a computer). Any legal action or proceeding arising under or relating to the Layered Work or this license shall be brought exclusively in the **United States District Court for the Middle District of Pennsylvania** (for federal claims) or a **state court of competent jurisdiction located in the Commonwealth of Pennsylvania** (for state-law claims), and each party submits to the personal jurisdiction and venue of those courts.
2. **Severability & Maximum Enforceability**: If any provision of this notice is held invalid, unenforceable, or narrowed by mandatory United States statutory law (including 17 U.S.C. §§ 102(b) or 107), that provision shall be enforced to the maximum extent permitted under United States law, and all remaining provisions—including reservation of copyright and patent rights, DMCA § 1202 CMI protection, negation of implied open-source licensing, denial-by-default on unanswered requests, prohibition of blanket requests, non-transferability, human-only request rules, liability disclaimers, and written permission requirements—shall remain in full force and effect.
3. **Preservation of Notices**: All copyright, attribution, CMI, and license headers in source files, data files, HTML metadata, `CITATION.cff`, and `NOTICE` must remain intact and must not be removed or obscured.
4. **Complete Disclaimer of Warranties & Defects**: Unless expressly agreed otherwise in a separate written contract signed by Daniel White (`1337farm`), the Layered Work is provided strictly **"AS IS" AND "AS AVAILABLE," WITH ALL FAULTS AND WITHOUT WARRANTY OF ANY KIND**, express, implied, or statutory, including without limitation any warranties of merchantability, fitness for a particular purpose, accuracy, title, quiet enjoyment, or non-infringement. **Daniel White (`1337farm`) is not responsible or liable for any defects, bugs, errors, security vulnerabilities, inaccuracies, data loss, or issues of any kind** caused by or arising from the software, data, tooling, or documentation.
5. **Limitation of Liability — No Responsibility for Usage, Third Parties, Costs, or Legal Fees**: To the fullest extent permitted by United States law, **Daniel White (`1337farm`) has zero responsibility or liability** for:
   - How any human, organization, AI model, agent, or third party accesses, reads, interprets, relies upon, or uses the Layered Work;
   - Any direct, indirect, incidental, consequential, special, exemplary, or punitive damages, lost profits, or business interruption;
   - **Any legal fees, attorney's fees, court costs, compliance expenses, regulatory fines, or other costs or fees** associated with reading the content, evaluating the repository, or using (or attempting to use) the software, tooling, or data.
   **Daniel White (`1337farm`) is legally not bound to be responsible for another person's, entity's, or system's usage**, integrations, outputs, or violations.
6. **No Duty to Govern, Monitor, or Enforce Compliance (No Waiver)**: **Daniel White (`1337farm`) assumes no obligation, duty, or responsibility to govern, monitor, audit, or enforce** whether any third party complies with this license. Any failure or delay in enforcing any provision of this license does **not** waive any right, claim, or remedy.
