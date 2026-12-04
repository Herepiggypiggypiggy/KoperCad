# Parts library: Wago, Phoenix Contact, Schneider, Siemens

Status: proposal (research and design only, no code). Owner of the crate: WS-07 (`novo-parts`).
Written 2026-10-15 from the project thread "Can we build an EPLAN-style parts library?".

## 1. The short answer

We can build a parts library that does what a designer needs (pick a real
article, get its ratings, size, terminals and symbol), but not by copying
EPLAN's library, and not by bundling the makers' CAD files into the
installer. The workable model is:

1. A **small curated core** we author ourselves (facts only), shipped with the app.
2. **Per-user import** of the makers' own free data, fetched by the user on
   demand and stored in their profile.
3. Everything works **offline** once imported, and nothing needs admin rights.

EPLAN's library is not EPLAN's own: the Eplan Data Portal is an exchange
platform where manufacturers supply the data. So the data we want exists
at the makers, in neutral formats. The portal and the EDZ packaging are
EPLAN's, and we do not use them as a source.

## 2. What is verified and what is not

Research tools were web search and page fetch only. No maker terms-of-use
page was read (the fetches returned the product pages, whose footers only
link to the legal text). **So every redistribution question below is open
until someone reads the actual licence text, or asks the maker.**

### Verified from a source (page read 2026-10-15)

| Fact | Source |
| --- | --- |
| Eplan Data Portal data is supplied and updated by the manufacturers (commercial data, function templates, logic macros, 2D/3D graphics, connection points, drilling patterns, DXF). | eplan.com/en/support/data-portal.html |
| Eplan-format download needs an Eplan software service agreement; a free Eplan Cloud account gives access to the portal under the Eplan Cloud terms; DXF is a choice. | same |
| WAGO offers CAE data for EPLAN, WSCAD, Zuken, StriePlan, AutoCAD Electrical, SEE Electrical; classification as eCl@ss and ETIM; 2D/3D CAD in 58 formats via WAGO PARTcommunity (CADENAS); the page calls the CAE data free. | wago.com/global/.../engineering-data |
| WAGO page does not state a login requirement, API or licence terms; DXF is not mentioned. | same (absence) |
| Phoenix Contact supplies product data for EPLAN (P8 file generator, Eplan Data Portal), WSCAD, SEE, AutoCAD Electrical, Zuken, AmpereSoft and others; it mentions ECLASS and BMEcat. | phoenixcontact.com/en-gb/product-data-for-your-engineering-process |
| That page does not mention STEP, DXF, ETIM, an API, a login or terms. | same (absence) |
| Phoenix Contact distributes product data to customers in ECLASS BMEcat format and maps its CAE data to ECLASS from 7.0. | eclass.eu best-practice entry |
| Schneider Electric has per-product CAD downloads ("Main Documents", CAD button, format picker). The FAQ does not list the formats or mention EPLAN, and states no terms. | se.com FAQ FA372855 |
| ETIM Classification Model is licensed under the Open Data Commons Attribution Licence ("free to use for everyone"); redistribution needs attribution and the licence notice kept. Language versions may be limited to national members. | etim-international.com/?p=1811 |

### From a secondary source only

- Siemens delivers CAx data (EDZ for EPLAN) through the Industry Online
  Support "CAx data" tab and a CAx Download Manager that needs Java. Source is a
  third-party blog, not Siemens. The same blog says plain CAD downloads hold
  only 2D/3D graphics without connection points.

### Inferred, not verified (treat as hypotheses)

- STEP is available for all four makers (very likely; not confirmed per maker above).
- Siemens and Schneider provide ETIM and ECLASS values; ECLASS Advanced
  content may require a paid ECLASS licence, ECLASS Basic is generally free. Check eclass.eu.
- Makers' terms probably allow personal use of downloads in a design project
  but not redistribution of the files as a library. This is the common
  pattern, and is exactly why we assume no redistribution until proven otherwise.
- Bare technical facts (rated current, width) are not copyrightable the way
  files and descriptive text are, but a large systematic copy of a maker's
  database can still be restricted (database rights in the EU). Take legal advice before shipping any bulk set.
- An EDZ file is a zip with XML part data plus macro files. We have not
  opened one; the exact layout must be checked on a real file before writing a parser.

## 2a. The makers' terms of use (read 2026-10-15)

Method: each maker's general website terms were fetched and summarised by a
small model, quotes below are from that summary, not from a lawyer's read.
Product-download pages can carry their own terms that these pages do not
show (Schneider says so explicitly). **None of the four texts grants a right
to redistribute downloaded data, and none forbids a user importing it for
their own project by name. That is silence, not permission.**

| Maker | What the text says | What it means for us |
| --- | --- | --- |
| WAGO (website terms of use) | Section 1.2: certain "non-binding information and software" is available for download; no express usage rights are granted. 2.1(iii) bars infringing IP; 2.3 excludes liability for free content; 3.2 requires export-control compliance when passing content to third parties. Does not address copying, redistribution or CAD files. | Personal import looks fine. Redistribution is not granted, so do not ship. Ask. |
| Phoenix Contact (the page found is the cxE manual's legal notice, not the website terms) | Manual is copyright protected; reproduction and public distribution need written consent. Nothing about CAD or data downloads. | **The real website and e-shop terms were not found.** Open. |
| Siemens (siemens.com terms of use) | Only the table of contents came back: A.4 "Right of use to Information, Software and Documentation", A.5 "Intellectual Property". Clause text and the Industry Online Support / CAx terms were not read. | Open. Read A.4 and A.5 in a browser. |
| Schneider Electric (se.com terms of use) | Section 2: no reproduction "other than for your own personal, non-commercial use"; access is "a non-exclusive license to consult it on an as is basis"; "all other rights are reserved". Section 8: materials are presented "solely for the purpose of promoting Schneider Electric products". Certain pages may have specific terms. | Strictest. Redistribution is out. Even use inside a commercial project is arguable; ask. Do not scrape. |

Consequences for the design, unchanged: no maker file in the installer, no
bulk copy, import from a file the user obtained themselves, `provenance`
on every part, local storage only. Add: no scraping or automated download from
any maker site (Schneider's text does not address it, so assume not allowed).

### Draft questions for the owner to send (not sent by us)

To each of WAGO, Phoenix Contact, Siemens, Schneider Electric (adjust the maker name):

> We are developing KoperCAD, a desktop electrical CAD program for Windows. We would like our
> users to be able to use your product data in their own projects. Please tell us in writing:
> 1. May a user download your CAE/CAD data (ETIM/ECLASS or BMEcat data, STEP, DXF, EPLAN/EDZ) from your site and import it into KoperCAD for their own projects?
> 2. May KoperCAD ship a small list of your article numbers with basic technical values
>    (rated current, width, ETIM class) typed from your public datasheets?
> 3. Do you have a documented API or a bulk data feed we may use, and on what terms?
> 4. May KoperCAD ship your STEP or 2D symbol files for a small set of articles, with attribution?
> 5. Who is the right contact for CAE data partnerships?

Siemens and Phoenix: also ask which terms govern the CAx download manager / Eplan data export.

## 3. What we may ship versus fetch per user

| Item | Ship in the installer | Fetch per user |
| --- | --- | --- |
| Our own authored part rows (order number, maker, type, a few rated values we typed from datasheets, our own descriptions) | Yes, small set (section 6) | n/a |
| ETIM class and feature codes | Yes, with attribution and licence notice | Language versions that are member-only: fetch |
| Our own symbols (IEC 60617, drawn by us in `novo-symbols`) | Yes | n/a |
| Maker STEP / DXF / 2D symbol files | **No** | Yes, user downloads from the maker, we import from a file or folder |
| Maker EDZ / EPLAN macros | **No**, and not parsed by default | Optional: user-supplied file, read for facts only (open question, section 9) |
| Maker BMEcat / ECLASS catalogs | **No** | Yes, user-supplied file |
| Maker descriptions, images, datasheet PDFs | **No** | Link only |
| EPLAN's library or Data Portal content | **No, never** | **No** |

"Fetch per user" means the user obtains the file themselves (browser or
the maker's own tool) and points KoperCAD at it, or later, if a maker
documents a public API with terms that allow it, KoperCAD fetches it with
the user's own account. We never proxy through a server of ours, and
nothing is needed beyond a normal user profile.

## 3a. One-click Import (owner direction, 2026-10-15)

Direction: the user downloads the models themselves, the data is saved on
their device, and importing a part is one click, like the Eplan Data
Portal. Nothing goes through our servers and nothing is bundled.

**The part browser.** A window (opened by the `parts` command) lists parts from the local catalog (the
authored core set plus everything already imported) and from a small
bundled **index of article numbers and maker page links** (links only,
no maker content; to be confirmed with the makers in section 2a). Each row
has one button:
- **In library** (green) when the part and its files are saved locally;
- **Import** when it is not.

**What "Import" does, by flow.** Two flows exist; each maker uses the one its
terms allow (table below). Both end the same way: the files are copied to
`%LOCALAPPDATA%\KoperCAD\Catalog\Sources\<maker>\`, hashed, parsed into a
`CatalogPart` with `provenance` (maker URL, file name, date, user), and the
row turns to **In library**. No admin rights, no service.

- **Flow A, in-app fetch.** KoperCAD requests the file from the maker's
  own server, on the user's machine, with the user's own network and (if the
  maker needs one) account. Only allowed where the maker documents a
  public API or file URL and its terms permit automated access, ideally in
  writing. Never through our servers; never scraping.
- **Flow B, hand-off (default).** Import opens the maker's product page in the
  user's browser, KoperCAD watches the user's `Downloads` folder (their own
  profile folder, readable without admin; the user can switch the watch off
  or pick another folder) for a matching STEP, DXF, BMEcat or zip, and imports
  it when it lands, with a preview. A "drop a file here" area covers other
  cases. For the user this is: click Import, click the maker's download
  button, done. The download itself is the user's own, under the maker's own
  terms and any login.

**Per maker, from the terms in section 2a.**

| Maker | Terms found | Flow now | Flow A when |
| --- | --- | --- | --- |
| WAGO | Silent on automated access. Captured: CAD comes from CADENAS PARTcommunity behind a WAGO login (section 3c) | B, permanently | Only a CADENAS/WAGO API agreement |
| Phoenix Contact | Website terms not found; names EPLAN Data Portal and other portals as channels. Captured: the Eplan portal needs an Eplan ID (section 3c) | B, permanently for the Eplan portal | Terms read and a documented feed or written OK |
| Siemens | Clause text not read; the CAx tool is an interactive Java download manager | B | Terms read and a documented feed or written OK |
| Schneider | Strictest: copying only for personal, non-commercial use; page-level terms may apply; automated access not addressed | B (opens the page, user downloads) | Written OK only |

So today every maker is flow B. That is not a downgrade of the experience:
the click-through is the same, and we stay on the right side of terms we
have not fully read. If a maker says yes to flow A, only the fetch step of the
importer changes.

**What the app must not do:** crawl a maker's site, download in the
background without the user's click, cache a maker's files for other users,
sync imported files between users, or include imported files in a shared
project export unless the user chooses to (the project keeps only the
part data it uses, not the CAD file, and a project that embeds a maker
file warns that redistribution is the user's responsibility).

**Same pattern for ETIM.** The ETIM model is openly licensed, so the
model file itself can be bundled with attribution (section 3) and needs no import click.

## 3b. Decision: true one-click Import, fetched inside KoperCAD (2026-10-15)

Owner decision (decision card, relayed by the coordinator): Import downloads
inside KoperCAD. This replaces "flow B by default" in section 3a; flow B
stays as the fallback. The limits below are part of the design.

**Limits (all must hold)**
1. A fetch happens only when the user clicks Import on one part. No background
   fetching, no prefetch, no bulk or crawl, no "import all".
2. The request goes from the user's machine to the maker's own public source.
   Never through a server of ours; nothing is bundled.
3. Saved to the per-user library with its source record (URL, date, hash,
   maker, file name). No sharing between users, no sync of maker files.
4. Rate limit: one fetch in flight, a pause between fetches, honour
   `robots.txt`, `Retry-After` and 429/403 (stop, do not retry around it),
   identify honestly with a `KoperCAD/<version>` user agent.
5. **First-use notice**, shown once per maker, text: "This data belongs to
   <maker>. KoperCAD downloads it to your computer for your own use in your
   projects. Do not share or resell it." The user confirms once.
6. No admin rights; HTTPS through the Windows certificate store; the user's
   proxy settings are respected.

**Fallback to flow B (open the page, watch Downloads, import)** whenever
the source needs a login, blocks automated fetching (403/captcha/consent
wall), returns something that is not the expected file type, or the maker is
not marked "fetch enabled" in the app's source table. The button then reads
"Open page" and the rest is as in 3a.

**Source adapters.** One small adapter per maker: `resolve(article) ->
list of file URLs + kinds` and `fetch(url) -> bytes`. The table of enabled
makers ships in the app as data, so a maker can be switched off without a
release if it objects or changes its site.

**What is not yet known (blocks the Wago/Phoenix adapter).**
- WAGO's product page loads its Downloads tab dynamically. The static
  page fetch showed no file links or API, and this build environment cannot
  open the live site (outbound connection blocked), so **the real file URLs
  are unverified**. They must be captured once on a normal machine
  (browser developer tools, network tab on the Downloads tab) and written
  into the adapter with a sample file for tests.
- Phoenix Contact: the product page could not be fetched at all here, and its
  website terms are unread. Its engineering data is documented as going through
  the EPLAN Data Portal and other portals, not as a plain file link.
- Both remain flow B until their real URLs and terms are confirmed, then the
  adapter switches on. We do not guess endpoints.

**Risk the owner accepted.** The terms read so far are silent on automated
download, and Schneider limits copying to personal, non-commercial use.
In-app fetch on the user's click is the closest equivalent to the user clicking
the download button themselves, but it is not confirmed by any maker.
Switching a maker off is a data change, and the section 2a questions still
should be sent.

## 3c. Capture results (owner, 2026-10-15)

**WAGO 2002-1201, captured by the owner in a browser.** The CAD button on the
product page leads to CADENAS PARTcommunity
(`wago.partcommunity.com/3d-cad-models/?catalog=wago&part=2002-1201`).
- A WAGO account login is required.
- The user picks a format (STEP AP214), the server builds the file through a
  JSF session (POST `index.xhtml`, then polling `.../comet?cwid=...`), and the
  download is `partserver/preview/<job id>/WAGO_20021201HI.zip` with a
  per-request job id. There is no static URL, and the site sits behind Cloudflare.
- The ZIP (about 50 KB) holds `2002-1201_HI.stp` (STEP AP214, about 278 KB)
  and a readme that links `https://www.cadenas.de/terms-of-use-3d-cad-models`.
  No terms are shown to accept.

**Consequences.**
1. **WAGO is flow B only.** In-app fetch is not feasible: it needs the user's
   login and a server-side build, and driving that session from the app would
   be exactly the automated access we ruled out. "Import" opens the PARTcommunity
   page; the Downloads watch imports the ZIP. WAGO stays `fetch_enabled: false`.
2. **The importer takes the ZIP as served.** It reads the STEP file inside
   (size) and the readme (terms link), stores the ZIP unchanged and records the
   terms link in the source record (`terms_url`). The watcher recognises the
   file by the digits of the order number in `WAGO_20021201HI.zip`.
3. **The terms that apply are CADENAS's**, not only WAGO's. Not read yet; the
   section 2a questions to WAGO should also ask about the PARTcommunity route.
4. **Later option, not now:** a CADENAS PARTcommunity API or the Eplan Data
   Portal. Either needs its own agreement or account terms. The Eplan Data Portal
   is EPLAN's platform, so it is a source only if its terms permit use outside
   EPLAN; do not assume so.
5. **Phoenix Contact** stays on flow B: its product page returned a server
   error on 2026-10-15, so there is no capture yet. Retry later.

**Phoenix Contact UT 2,5 (3044076), captured by the owner 2026-10-15.**
- The Phoenix product page returned an error page in his browser (en-us,
  en-nl, en-gb), so there is no capture from Phoenix's own site.
- Route tried: the Eplan Data Portal (`dataportal.eplan.com/part-details/PXC.3044076`,
  which redirects to `.../PXC/PXC.3044076/id-416856`). The part page loads
  without login (last updated 02/09/2026). The Download button redirects to
  `login.eplan.com` (Eplan ID); signing in means accepting the Eplan Cloud
  terms. No file request was seen.
- Untried Phoenix routes: the EPLAN P8 file generator
  (`phoenixcontact.com/en-gb/products/eplan-p8-file-generator`: item numbers
  in, EDZ ZIP out), and the WSCAD, Zuken and AmpereSoft portals.

**Consequences for Phoenix.**
1. Flow B only, same as WAGO. We build **no automated access to the Eplan
   portal**: it is EPLAN's platform behind an Eplan ID and Eplan Cloud terms.
   Phoenix stays `fetch_enabled: false`.
2. **The importer accepts an EDZ.** A `.edz` (or a `.zip`) is stored unchanged.
   Its XML members are handed out as `ImportOutcome.xml_members` for the app to
   pass to the EPLAN parts reader in `novo-interop` (#347). `novo-parts` cannot
   call that reader itself: `novo-interop` depends on `novo-parts`. The inner
   XML of an EDZ may not be the "parts management" export that reader was
   written for. That is unverified, and the reader reports what it cannot read.
3. The source record's `terms_url` comes from the file's readme when it has
   one, otherwise from the maker's entry in the source table (data, filled in
   by whoever verified the terms; nothing is guessed).
4. The Downloads watch accepts an EDZ by type, since generator output is
   probably not named after the article. Other ZIPs are still matched by the
   order number in the file name.
5. Untested, for a later capture: whether the P8 file generator needs a
   login, and what is inside its EDZ. A real EDZ (any maker) in the project
   files would let us test against it.

**Phoenix UT 2,5, second capture (DXF route, owner, 2026-10-15).** On the
Eplan Data Portal part page the Detail view menu offers "Download DXF data",
"Add to my download list" (EDZ / EPLAN macro), "Download commercial data" and
"Data sheet". The DXF download is `POST https://dataportal.eplan.com/api/download/dxf_data/part`
(status 200, sent by the page's JavaScript, response about 16.6 KB, a DXF or a
ZIP of one). It needs a free Eplan ID, and signing in accepts the Eplan Cloud
terms. The request body has not been captured.

**Decision unchanged: no automated access to the Eplan portal.** It is a
logged-in service under terms we have not cleared, even though a single POST
would be easy to script. What we use from it instead:
1. **A user-downloaded DXF is a good 2D source.** The importer stores a DXF, or
   a ZIP or EDZ holding one, and hands its text out as `ImportOutcome.dxf_members`.
   The app passes it to the DXF reader in `novo-interop` to make the part's 2D
   outline or symbol candidate (`novo-parts` cannot call it: `novo-interop`
   depends on `novo-parts`). Turning the DXF into an outline is that reader's
   work and is not done here; what a real portal DXF contains is unknown.
2. **EDZ** from the portal's download list or the Phoenix generator goes
   through the EDZ path above.
3. **The Downloads watch matches a DXF by the order number in its file name.**
   The portal's file name is unknown; if it carries no article number, the user
   drops the file on the window instead. We do not import unrelated DXFs from
   Downloads.
4. Source record: kept as for any file; `terms_url` from the maker entry in the
   source table.

## 3d. Source table per maker (survey relayed by the coordinator, 2026-10-15)

This table was compiled by the coordinator thread from fetched pages and
relayed to this one. I have not re-fetched the pages. "Verified" means the
survey read it on the maker's or portal's page; "third party" means only an
outside article says so. **No maker's own CAD terms have been read by anyone;
CADENAS terms are unread; TraceParts terms require written consent for
commercial use.** Every row is hand-off (flow B); `fetch_enabled` stays false.

| Maker | Where the user gets CAD | Login | Formats | Terms status |
| --- | --- | --- | --- | --- |
| Schneider Electric | CAD button on each product page on se.com (free), TraceParts links. Page: `se.com/au/en/work/support/cad-files-drawings/automation-cad-files` | Not stated (the FAQ and page describe no login) | DXF, DWG, STEP AP203/214/242, IGES (verified) | se.com website terms read (personal, non-commercial copying, section 2a); CAD-specific terms unread |
| WAGO | CADENAS PARTcommunity `wago.partcommunity.com` (verified, owner capture, section 3c) | Yes, free WAGO login | STEP AP214 in a ZIP with readme (captured); other formats per portal | CADENAS terms (`cadenas.de/terms-of-use-3d-cad-models`) unread; WAGO website terms silent |
| Siemens | CAxOnline / Industry Online Support CAx tab | Free Siemens account (third party) | DWG, DXF, STEP, IGES (third party); EDZ for EPLAN | Unread. Siemens parts are also on TraceParts |
| Phoenix Contact | Its own page lists only CAE systems; a 2010 article (third party) says CAD is on TraceParts. Owner capture: the Eplan Data Portal gives DXF and EDZ behind an Eplan ID (section 3c) | Yes for the Eplan portal | DXF (captured), EDZ | Unread; Eplan Cloud terms apply to the portal |
| TraceParts (aggregator) | Several makers' CAD | Free account | Many | Written consent required for commercial use. Not a source for KoperCAD to ship from or script |

**First Import target: Schneider's product-page CAD button.** It is the one
maker route found with a free, per-product CAD download and a named format
list, and no login mentioned. Import opens the product page and the Downloads
watch imports the DXF, DWG or STEP the user saves. Notes:
- **Page address (best found, unverified).** Search results for LC1D09BD show
  the pattern `https://www.se.com/<country>/<language>/product/<reference>/<slug>/`
  (for example `/us/en/`, `/ie/en/`, `/fr/fr/`), where the slug is a localised
  description. The built-in source table uses
  `https://www.se.com/ww/en/product/{order}/`. Whether the `ww` site exists
  and whether the address works without the slug is **unverified: confirm with
  one real download**. The page is marked `page_verified: false`, and
  the app says so. I could not read a product page myself: se.com's robots.txt
  disallows my fetch tool, which is another reason to leave fetching off.
- **File naming:** not found in the CAD page text or anywhere else. The
  Downloads watch matches by the order number in the file name; if
  Schneider's names do not contain it, the user drops the file instead.
- **Built-in table** (`SourceTable::builtin()`): Schneider as above (unverified);
  WAGO `wago.partcommunity.com/3d-cad-models/?catalog=wago&part={order}`
  (confirmed by the owner's capture for 2002-1201); Phoenix Contact
  `dataportal.eplan.com/part-details/PXC.{order}` (confirmed for 3044076, the
  download there needs an Eplan ID); Siemens no address yet. All four have
  `fetch_enabled: false`.
- DWG is stored but not read: the importer reads STEP size and hands out DXF,
  and there is no DWG reader.
- Because the se.com website terms limit copying to personal, non-commercial
  use, the first-use notice stays in place and the question list (section 2a)
  asks Schneider about CAD use in commercial projects.

## 3d-2. CAD file matching (Add CAD files)

Why: the hardware test of 2026-10-28 showed that real CAD downloads are not
named after the article. Schneider's LC1D09 model arrives as
`MCADPP0003371_3D-simplified.stp` and its drawing as
`MCADPP0003371_2D-front.dxf` (a document id, no order number), and the model
inside calls itself `LC1D09-18-DC`, a family of contactors. The old window
filed a dropped file under the selected part without a check, took only the
first of several dropped files, and the Downloads watch passed over any file
whose name did not hold the order number.

What happens now (`novo-parts::cadmatch`, window code `app/parts/cad.rs`):

- **Reading.** For a STEP file: `FILE_NAME`, the maker named in its header, the
  `PRODUCT` names (not `PRODUCT_DEFINITION`), and a size. For a DXF: the
  comment lines (the source path of a CAD export). For a ZIP or EDZ: member
  names and the STEP and DXF inside. Generic names (`NOT SPECIFIED`, `Part1`)
  are dropped.
- **Names against a part.** The order number in any name is the strongest
  evidence (`Verified`), counting the digits-only spelling WAGO uses and the
  stems a maker's recipe leaves out; a name that holds a longer article number
  starting with this part's (`LC1D09BD` vs `LC1D09`) belongs to the longer
  one. A type number is next, then a family range (`LC1D09-18` covers
  `LC1D09BD` to `LC1D18BD`; the letters after the range are noted when the
  part's description repeats them). A family, type or download set is only
  `Likely`, never `Verified`.
- **Download sets.** Files that share a document id (the first `_` segment
  of the name, eight characters or more with five digits or more) belong
  together. Once one is matched, the others in the same batch, and later ones
  through `cad-links.json` in the library folder, follow without naming the
  part. A link is saved only for files the matcher stood behind.
- **Size.** Compared with the part's dimensions with the axes sorted. A size
  from the solid fits within 15 %, is "a bit different" within 30 %, and
  speaks against the part beyond that. The box around all points of a STEP
  file can be 6 to 12 times too large (construction geometry), so such a size
  can only speak against a part (smaller than the part by 30 % or more along
  an axis), never for it.
- **What the user sees.** `Parts > Add CAD files...` (or drop one or more
  files on the window): a row per file, the parts it may be for with a verdict
  (Checked, Probably this part, Please check) and the evidence in words,
  tick boxes, and Import ticked. A family file can be stored for several
  parts. A single file dropped on a selected part is checked first; if it
  looks like another part's the panel opens with the reasons and a better
  home ticked, and nothing is stored until Import. A file that names nothing
  at all is imported and the result says that nothing was checked. The
  Downloads watch reads files whose names do not mention the part and imports
  one whose own names say it is for the part; the others are listed with
  the reason.
- **Accounts.** `MakerRecipe::account_note`: one sentence per maker saying
  whether an account is needed; KoperCAD never signs in, never asks for or keeps
  a password. Shown while the Parts window waits for a download and in the
  maker guide.

Verified against a real source: Schneider LC1D09 STEP and DXF (downloaded by
hand from se.com, 2026-10-28; kept out of the repository): the identity is
read in 8 ms, the family range and document id are found, the DXF follows its
STEP (`tests/cadmatch_real.rs`, run with `KOPERCAD_REAL_CAD_DIR`, which CI
does not set: it was run by hand). The size check uses the measured solid
(`measure_step`): the real LC1D09 model reads 45 x 77 x 95 mm and fits the
catalog part. Not verified: any WAGO, Siemens or Phoenix file (they need an
account the project does not have), and file names other than the ones above.
Files are read on a worker thread (`app/parts/identity.rs`), one after the other,
and the answer is kept for the file's size and modification time; the window
shows "Reading the files..." and handles dropped or picked files once they are
read, so a batch of large STEP files never stops it. A file for a variant
(`LC1D09BD`) can be taken as "Checked" for the base
article when the longer article is not in the catalog.

## 3e. Maker recipes (parts: maker packs)

One recipe per maker (`crates/novo-parts/src/recipes/`): WAGO, Phoenix
Contact, Weidmüller, Siemens, Schneider Electric, ABB, Rittal,
Murrelektronik, Lapp. A recipe is where KoperCAD keeps what it knows about
getting and reading one maker's data. It never signs in, never fetches and
never copies EPLAN's library; the user's download stays the only way in.

- **Route and steps.** The page, whether it needs a login, whether the route
  was captured by the owner (`Verified::OwnerCapture`: WAGO and Phoenix only)
  or is written from public descriptions (`Unverified`: the rest, which open
  the maker's home page and tell the user to search for the number). The Parts
  window shows the steps while it waits for the download.
- **Recognition.** The shape of the maker's order numbers (a type name such as
  `UT 2,5` where a number belongs gets a warning, not a refusal), the number
  variants in file names (ABB leaves off the `R1` suffix, Rittal the dot and
  series), the catalog packages and file types the Downloads watch accepts.
- **Reading.** `MakerRecipe::apply` turns BMEcat or CSV features (English,
  German, Dutch; units in the text or the name) into schema v2: rated values
  in SI under the `eng` keys, tagged `maker_datasheet`; connection kind and
  conductor range; terminals for a terminal block that states its connection
  count (names `1..N`, warned); ETIM/ECLASS codes; dimensions; price with its
  currency; lifecycle and successor; function and letter codes; provenance
  (`import:bmecat` / `import:csv`, not redistributable). Raw features stay in
  `data`. Nothing is guessed: a price without a currency, a power loss given
  per pole, a unit that does not fit, or a status wording it does not know is
  left as written and listed in the import summary.
- **Inputs.** BMEcat XML (also inside a catalog ZIP; other XML in a ZIP is
  still handed to the EPLAN reader), CSV (UTF-8 or Windows-1252, any
  delimiter; a spreadsheet must be saved as CSV first), STEP, DXF, EDZ, WAGO's
  ZIP.
- **Tests.** `tests/golden/<maker>/sample.*` with a recorded
  `sample.expected.json`, one per recipe. The samples are synthetic (see the
  README there); a real file replaces one with one command.

## 3e-2. BMEcat 1.2, prices and ETIM codes (2026-10-28)

Hardware reports (KC-06, KC-07, KC-08) showed that a real maker file would lose
its technical data and every price. What changed, and the rules behind it:

- **BMEcat 1.2 and 2005** are read by one reader (`novo-parts::bmecat`); the 1.2
  element names are mapped to the 2005 names.
- **A price says what it is for.** `Price` gained `unit` (empty means pieces):
  `per 100`, `per 1000 m`, `per pair`. It is stored in the catalog as an optional
  field, so older catalog files load unchanged. The quantity comes from
  `PRICE_QUANTITY` and `NO_CU_PER_OU`; the list price (`net_list`, smallest
  quantity) wins; a customer price is used only when it is the only one, with a
  note. Nothing is invented: a price with no currency, a zero or negative amount,
  an unreadable number or a quantity that is not whole is left out and listed.
- **ETIM codes are read through a release the user installs.** KoperCAD carries no
  ETIM codes and does not bundle the release (ETIM International publishes it; the
  download may ask for a sign-in, which happens in the user's own browser, so
  the "never store or ask for a password" rule holds). `EtimModel` reads the
  release's CSV tables by the codes in their columns, keeps a compact copy in the
  profile (`etim\etim-model.json`) and every import translates feature, unit and
  value codes through it. A code it does not know is left as it is and counted in
  the report with what to do. The reader has been tested on made-up tables in the
  layouts it documents, not on an actual release file.
- **Checks** the docs promised now run: sizes a file gives only in part, articles
  without an order number (listed), the table import's order-number check, and a
  part found in two files with different price or description (both files named).

- **CAD files the catalog lists (follow-up, 2026-10-29).** `ListedCadFile` (part key,
  file name, source) is read from `MIME_SOURCE` of each article (STEP, DXF, EDZ, ZIP
  only; at most ten per article). The key follows the part after the maker recipe has
  renamed the maker. `CadLinks` gained `listed` rows (file name upper case, part key;
  the `format` stays 1, older files load) and the download set of a listed name
  (`listed_sets`). Scores: `LISTED_FILE` 90 (above a hand-made set link 85, below the
  order number 100) and `LISTED_SET` 75, both Likely, never Verified. Written by
  `import_inbox` (not on a dry run) and by the one-click `ImportJob`.

How the user does it: `PARTS-BULK-IMPORT.md` (Parts window > More > Install ETIM
release, or `kopercad-cli parts etim <file>`).

## 3f. Library bundles (Export library, Import library)

Moving a library to another computer, or giving your own parts to a colleague,
is one file: a `.kcpl` bundle (`crates/novo-parts/src/bundle.rs`). Where: Parts
window, More, **Export library\u2026** and **Import library\u2026**; a `.kcpl` dropped on the
Parts window opens the same import dialog; `kopercad-cli parts export-library`
and `import-library` do the same without the window.

- A bundle is a ZIP: `manifest.json` (format, who made it, a notice, the parts
  the sender used but did not include), `parts.json` (the catalog format, read
  with the same migrations as a catalog file), `sources.json` (the file
  records) and `files/00001.bin` and so on.
- **Share** writes only parts you wrote yourself (`provenance.source` is
  `authored`). A part that came from a maker's catalog is not included; only its
  maker and order number go into the "used but not included" list, so the
  receiver can import it from the maker. CAD files are left out unless you
  confirm that they are yours to share; the confirmation is written into the
  bundle.
- **Backup** writes everything, with the maker files, for your own use on
  another computer. The bundle says it is a backup and the import asks for "It
  is my own backup" before any file is stored.
- Opening a bundle shows a preview (new parts, the same, different from yours,
  files) and changes nothing until you press Import. A part that differs from
  yours is kept as yours unless you choose to replace it.
- Safety: a file is stored under a number, never under a path from the bundle,
  through `LocalLibrary::store`, which builds the path itself. Every file is
  checked against its SHA-256. Limits, checked when the bundle is opened and
  before anything is stored: 100,000 entries, 512 MB per file, 64 MB per JSON
  member, 8 GB for everything it unpacks to (also summed from the manifest),
  and a member over 1 MB that unpacks to more than 250 times its size in the ZIP
  is refused as not a real CAD file or list. The format number must not be newer. Export writes one file at a time (read to check it, read again to write it, the manifest last), so a backup needs no memory for the whole library. Export and import run on a worker thread; a failed export leaves
  no half-written file.
- Restoring many files writes the records file once (`LocalLibrary::batch`, `StoreBatch::finish`), not once per file; the files are written as they are added and the records are merged into the file as it is at the end, so an import running at the same time is not lost.
- Not done: no merge of two edited versions of one part (the preview lists the
  difference and you pick one), no signing of bundles.

## 4. Offline and no admin rights

- The catalog is a file under `%LOCALAPPDATA%\KoperCAD\Catalog\` (already so in
  `novo-parts`: `user_catalog_path`). Imported maker files are copied into
  `...\Catalog\Sources\<maker>\` so a part keeps working when the download is gone.
- A project stores its own copy of every part it uses (already true:
  `novo_core::Part`), so a `.novo` file is complete without the catalog.
  Geometry used by the drawing (symbol, outline) is copied into the project too.
- No network is needed to open, edit or print. Fetch/import is an explicit user
  action and fails soft. No installer step, service or HKLM entry is involved.
- A company folder (any readable path, e.g. a share) can be added as an extra
  catalog source, same as the block libraries in DESIGN.md section 7.

## 5. Proposed part data schema

The current `CatalogPart` (maker, order number, type, description, letter
codes, keywords, dimensions, free `data`) stays valid. Version 2 adds
structure so classification, terminals and graphics are first-class.
Existing files load unchanged (`format: 1` is read, `2` is written).

```jsonc
{
  "format": 2,
  "parts": [{
    "manufacturer": "WAGO",
    "order_number": "2002-1201",
    "type_number": "2002-1201",
    "description": "2-conductor through terminal block, 2.5 mm2",   // ours, not copied
    "letter_codes": ["X"],
    "keywords": ["terminal", "feed-through"],
    "dimensions": { "width_mm": 5.2, "height_mm": 0, "depth_mm": 0 },
    "data": { "rated_current_a": 24, "rated_voltage_v": 800 },
    "class": { "etim": "EC000897", "eclass": null },              // codes only
    "terminals": [                                                // connection points of the part
      { "name": "1", "kind": "screwless", "wire_mm2": [0.08, 4.0], "side": "top" },
      { "name": "2", "kind": "screwless", "wire_mm2": [0.08, 4.0], "side": "bottom" }
    ],
    "function": "terminal",                                        // maps to a symbol in novo-symbols
    "assets": [                                                    // optional, local, never shipped
      { "kind": "step", "path": "Sources/wago/2002-1201.stp", "sha256": "..." },
      { "kind": "dxf2d", "path": "Sources/wago/2002-1201.dxf", "sha256": "..." }
    ],
    "provenance": { "source": "authored|import:bmecat|import:csv|import:step",
                    "file": "wago_2024.xml", "imported": "2026-10-15",
                    "licence_note": "user-supplied; not redistributable" }
  }]
}
```

Rules:
- `provenance` is required on every part. Anything with `import:` is excluded
  from export bundles and from the installer by construction.
- `class.*` holds codes, not text. ETIM text comes from the ETIM model file.
- `terminals` and `function` are what unlocks real value: a terminal strip
  can check wire range, a symbol can be chosen from the part, and cabinet
  layout gets the outline from `dimensions` or the STEP bounding box.
- This is a `novo-parts` format; if a field needs to live in the project
  `Part`, WS-02 decides. Today it fits in `Part.properties`.

## 6. Import path

One importer trait per source, all producing `CatalogPart` plus a report:

1. **CSV/Excel** (exists): `import_catalog` with header mapping. First tool, works with
   any maker price list or the user's own sheet.
2. **BMEcat / ECLASS XML**: Phoenix Contact names this as its format. Read
   article, features, ETIM/ECLASS class. Needs one real sample file to
   write the mapping from, we have none yet.
3. **STEP**: read only the bounding box (width, height, depth) and keep the
   file as an asset. No B-rep processing in Phase 1; a 3D viewer is later.
4. **DXF 2D**: keep as an asset; later extract an outline for the layout view.
5. **EDZ** (optional, user-supplied): read part facts and connection points
   only if the sample shows it is workable, and only if the terms allow it.
   We do not copy EPLAN macros or symbols into KoperCAD.

Every import shows a preview (what is added, what changes, what is skipped
and why) before writing, the same as `preview_merge` today.

## 7. First set of parts per maker (authored by us, from datasheets)

Small on purpose: enough for Gate 1 style drawings and for tests. Order
numbers must be checked against the maker's current catalogue by whoever
types them (the existing starter set already carries that warning).

| Maker | Family | Why |
| --- | --- | --- |
| WAGO | 2002 series feed-through terminals (2.5 and 4 mm2), PE terminal, 2002 end plate and jumper | Typical strip content |
| WAGO | 221 and 2273 splicing connectors | Common in panels, no strip |
| Phoenix Contact | PT 2,5 / PT 4 push-in feed-through, PT-PE, end cover, bridge | Same role as WAGO, lets the join rule be tested across makers |
| Phoenix Contact | UT 2,5 / UT 4 screw terminals, UT PE | Screw variant |
| Siemens | 3RT2 contactors S00 to S3, 3RV2 motor protection breakers, 5SL MCBs, 3RU thermal relays | Already partly in the starter file |
| Siemens | S7-1200 CPU and a few SM modules | PLC channel lists (novo-plc) |
| Schneider | LC1D contactors, GV2 motor breakers, iC60 MCBs | Same roles as Siemens |
| Schneider | ATV320 / ATV340 drives, M241/M262 CPU | Motor drive and PLC cases |

Target: roughly 15 to 25 rows per maker, typed from the maker's datasheet by someone with the datasheet open. Not yet written: order numbers and dimensions must not come from memory.
We do not paste maker descriptions.

## 8. Phased plan

| Phase | Deliverable | Needs |
| --- | --- | --- |
| P0 | Terms read for WAGO, Phoenix (manual only), Siemens (headings only), Schneider (section 2a). Still to read: Phoenix website terms, Siemens A.4/A.5, ECLASS licence, product-page terms. The owner sends the draft questions in section 2a; record answers here. | A person; nothing to build |
| P1 | Schema v2 in `novo-parts` (read v1, write v2), `provenance`, `terminals`, `class` fields. Authored sets for the 4 makers (section 7). Attribution screen for ETIM. | WS-07 |
| P2 | Part browser with per-part Import (flow B first, then in-app fetch per section 3b), BMEcat importer, STEP bounding-box reader. Flow A per maker only after written OK. | One real BMEcat and a few STEP files per maker |
| P3 | Asset store, outline-from-STEP for cabinet layout, symbol choice by `function`. | WS-15, WS-05 |
| P4 | Optional EDZ reader, optional maker web fetch where terms allow, company-folder catalogs, 3D view. | P0 answers |

## 9. Open questions for the owner

1. Will you send the section 2a questions to the makers (we do not contact them)?
2. Is reading an EDZ file the user already owns acceptable to him, given EPLAN's terms? Default: skip until P4.
3. Which Siemens and Schneider PLC and drive families does he actually use? That fixes the section 7 list.
