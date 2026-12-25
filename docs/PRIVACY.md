# freeRGB privacy notice - DRAFT FOR LAWYER REVIEW

> **Status: engineering draft. Not reviewed or approved by a lawyer.** It describes
> what the code does; square brackets need the owner's details or a review. The
> sources behind the open questions are listed in section 9.

## 1. Controller

The private owner of the project. The website links to the owner's legal notice and
privacy policy (<https://leotrax3d.dev/impressum.html>,
<https://leotrax3d.dev/datenschutzerklaerung.html>). [Owner: confirm that they also
cover freeRGB, its website and its online services, or provide own ones.]

## 2. Summary

- Lighting, cooling, profiles and settings stay on the computer. No account is needed.
- If you agree, the app reports its installation, starts and crashes, with the freeRGB
  version and Windows or Linux. No name, no device ID. Only daily totals are stored.
- A problem or crash report is sent only after you have read it and pressed the button.
- Ratings and download counting are off until you switch them on.
- The app contacts GitHub for effects, hardware modules and updates.

## 3. What is sent

| # | What | When | Data | Recipient | Stored for |
|---|---|---|---|---|---|
| 1 | Usage counts | After you agreed in the setup or the settings. About a minute after the start, then at most hourly | freeRGB version, Windows or Linux, and numbers: installed, started, started at sign-in, window opened, crashed; once a day "active today", once a month "active this month" | Supabase | Daily totals, not related to a person, without time limit |
| 2 | Problem or crash report | You read the report and press "Send report" | The text shown: version, system, devices, modules, setup and service state, last log lines; for a crash also the place in the program. What you add yourself. User and computer names, paths, serial numbers, network addresses and names you chose are removed first | Supabase | 90 days, or until you delete it in the settings |
| 3 | Ratings | After you switched online features on in the Marketplace | IDs of the effects shown, your stars, a random key made on your computer (the server stores only its hash) | Supabase | Until you withdraw the rating or switch the features off; 365 days after your last change at the latest |
| 4 | Effect downloads | After you switched on counting as well | Effect and version | Supabase | Totals, not related to a person, without time limit |
| 5 | Protection against abuse | With every message of 1 to 4 | Your IP address, turned into a hash with a random value that is deleted after a day | Supabase | At most until the limit ends (one hour), removed within the next hour |
| 6 | Effects, modules, updates | When you use them, or automatically if you switched that on | Request to GitHub with your IP address | GitHub | See GitHub |
| 7 | Website | When you open it | Request to GitHub Pages with your IP address | GitHub | See GitHub |

With every connection the recipient's servers necessarily see your IP address and
technical details of the request. Supabase keeps such logs for one day on the plan
used [verify in the project's settings].

Notes:

- The app remembers on your computer whether you agreed, which day and month were
  counted, what is still to be sent, and the deletion codes of your reports
  (`usage.json`), the switches of the Marketplace (`online.json`) and the rating key
  (`rating-key`).
- Not sent: sensor values, profiles, macros, screen or audio content, serial numbers.
- What you type into a report yourself is not checked. Please leave out personal data.

## 4. Purposes and legal bases

| Purpose | Rows | Legal basis (draft) |
|---|---|---|
| Know how many people use which version and where it crashes, to improve freeRGB | 1 | Consent, Art. 6(1)(a) GDPR and section 25(1) TDDDG |
| Find and fix a reported problem | 2 | Consent, Art. 6(1)(a) GDPR |
| Show and collect ratings and download numbers | 3, 4 | Consent, Art. 6(1)(a) GDPR and section 25(1) TDDDG |
| Keep the service available | 5 | Legitimate interest, Art. 6(1)(f) GDPR [balancing to be written] |
| Deliver effects, modules, updates and the website | 6, 7 | [to be decided] |

A "no" has no disadvantage. You can withdraw consent at any time for the future:
Settings, "Privacy" for row 1; Settings, "Delete my sent reports" for row 2; the
switches in the Marketplace for rows 3 and 4. Counts already added to a daily total
cannot be taken out again, because nothing links them to you.

## 5. Recipients

- **Supabase** hosts the database in the region eu-west-1 (Ireland) as a processor.
  [Owner: the data processing addendum is part of Supabase's terms; keep a copy with
  its date, and check the list of sub-processors and transfers outside the EU.]
- **GitHub** hosts the website, effects, modules and releases. [Role and transfer
  basis to be assessed.]
- Reports and counts can only be read by the owner, through a sign-in with a second
  factor or through the Supabase account.

## 6. Deletion

A job in the database removes expired data every hour. Reports can be deleted in the
app on the computer they were sent from; this works with a code stored there. If
that file is lost, the report disappears after 90 days.

## 7. Your rights

[To be completed by the lawyer: access (Art. 15), rectification (16), erasure (17),
restriction (18), portability (20), objection (21), withdrawal of consent (7(3)),
complaint to a supervisory authority (77). Contact: [e-mail].] The counts cannot be
assigned to a person, so access to them is not possible (Art. 11 GDPR) [review].

## 8. The question in the app

It names what is reported in its first sentence, nothing is selected in advance, and
"Yes" and "No" have the same size, colour and place. Closing it counts as "No". It is
asked once; people who already use freeRGB see it once after the update. If more is
to be reported later, the question must be asked again (`QUESTION_VERSION` in
`crates/freergb-daemon/src/usage.rs`).

Agreeing to the earlier online service (Appwrite) does not count for this one.

## 9. For the review

Please look at these points:

1. Whether one question may cover counts of installation, starts and crashes together.
2. Whether the wording in section 4, the legal bases and Art. 11 hold.
3. Whether the notice at leotrax3d.dev is enough, and whether a legal notice under
   section 5 DDG is needed for a private, free project.
4. Transfers outside the EU by Supabase, GitHub and their sub-processors.
5. Users under 16 (Art. 8 GDPR).

Sources used by engineering (not legal advice):

- German data protection conference, guidance on digital services:
  <https://datenschutzkonferenz-online.de/media/oh/OH_Digitale_Dienste.pdf>, margin
  numbers 26, 44, 48, 52, 53, 61, 62, 77, 87 to 90, 126 to 137.
- EDPB, report of the cookie banner taskforce, paragraphs 15 to 19:
  <https://www.edpb.europa.eu/system/files/2023-01/edpb_20230118_report_cookie_banner_taskforce_en.pdf>
- Austrian Federal Administrative Court 2026 on a highlighted "accept":
  <https://www.dr-datenschutz.de/oebvwg-optionen-im-cookie-banner-muessen-gleichwertig-sein/>
- Supabase data processing addendum:
  <https://supabase.com/legal/customer-resources/data-processing-addendum>

## 10. Changes

[Version and date of this notice; how users are told about changes.]
