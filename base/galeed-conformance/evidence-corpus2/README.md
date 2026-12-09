# evidence corpus

The generated corpus of `courtevidence/2` (docs/courtevidence-v2.md), built
by `gen.py --seed N` from the law and HARNESS-EVIDENCE2.md, borrowing the
`galeed/1` generator's signing path (`../corpus/gen.py`, which needs
`pycryptodome`) to build ledger entries. Seed 1 is committed;
`../compare-evidence2.py` runs a candidate named by `GEV2_CANDIDATE` and the
criterion `../evidence2-py/gev2.py` over `manifest.json`, counts every
divergence and every disagreement with the generator's prediction, prints
the first sixty, and exits 1 where it found any. The file `--` of this
directory is an argument-vector witness; a script that globs here copies it
as `./*` or after `--`.

- `manifests/`: manifests and near-manifests for `check`.
- `files/`: byte strings for `digest`.
- `audits/`: `galeed/1` audit inputs (HARNESS.md's shape: `root`, `anchors`,
  `basis`) for `pick-recipient`; the root is the judge key's address, drawn
  from the seed, and the entries travel as the bytes counted records carry.
- `recipient-check` cases carry their argument in `args` and no file; their
  `path` is `(argument)` followed by the case's name in the list below.

`manifest.json` lists every case as `{cmd, args, path, note, predicted}`, or
as `{argv, path, note, predicted}` where `argv` is the whole argument vector
after the executable name; paths are relative to this directory; a case
whose `predicted` is `null` is harness misuse and the expected answer is
exit code 2 with no output. The seed draws the keys, the digests and the
recipients' payloads and never the case list; the two equal-`seq` fork cases
search over `effective` so that each `entry_id` order appears under every
seed. The prediction is the generator's own reading, written by hand from
the text, and never authoritative. Every recipient witness built from a
seeded payload whose property a payload could disturb (a checksum that
verifies or fails, one padding bit set, one letter in uppercase, a count of
characters under a checksum that verifies) is built under an assertion of
that property, so that no seed's payload can turn a witness into another
case: a seed under which a property failed would stop the generator. The
witnesses built by a fixed change to a well-formed recipient need none.

## Closed boundaries (law §8.1's precondition)

### §2 the manifest (`check`)

| boundary | fails | passes |
|---|---|---|
| `canonical(b)`, its eight tokens | `canon_utf8`, `canon_json`, `canon_empty`, `canon_number`, `canon_negative_bytes`, `canon_bytes_2_53` (the other side of `ok_max_bytes_tilde`), `canon_depth`, `canon_dup_key`, `canon_key_charset`, `canon_value_charset_name`, `canon_value_charset_tab`, `canon_value_charset_del`, `subject_extra_non_prose_control`, `canon_pretty`, `canon_trailing_newline`, `canon_unsorted` | every accepted case; `ok_subject_prose_subtree` (an `_md` member inside `subjectRef`) |
| root an object | `root_array`, `root_string` | every accepted case |
| required members, each of the four, then closed | `missing_spec`, `missing_subject`, `missing_party`, `missing_and_extra` (`files`), `closed`, `closed_note` | `ok_minimal` |
| `spec`: one of the two literals, byte for byte, and a string | `spec_v3`, `spec_v0`, `spec_v2_trailing_space`, `spec_v2_leading_space`, `spec_v2_upper`, `spec_v2_all_upper`, `spec_v02`, `spec_v2_dot_zero`, `spec_v20`, `spec_v12`, `spec_v1_trailing_space`, `spec_v1_upper`, `spec_no_number`, `spec_no_slash`, `spec_both`, `spec_empty`, `spec_galeed`, `spec_number_alone`, `spec_int`, `spec_array`, `spec_null`, `spec_bool`, `spec_object` | `courtevidence/2`: every other accepted case; `courtevidence/1`: `ok_spec_v1`, `ok_spec_v1_full`, `ok_spec_v1_empty_files`, `ok_twin_v1` |
| the two literals name one grammar: one manifest under each literal, two digests; faults under `courtevidence/1` | `spec_v1_file_fault` (`E_FILE_NAME`), `spec_v1_closed` (`E_MANIFEST_CLOSED`) | `ok_twin_v2`, `ok_twin_v1` |
| `subjectRef`: object, `kind` token, known kinds' tables, `note_md` of `hash` | `subject_not_object`, `subject_kind_empty`, `subject_kind_space`, `subject_evm_missing_id`, `subject_hash_missing_sha256`, `subject_hash_upper`, `subject_hash_upper_prefix`, `subject_hash_note_int`, `subject_hash_note_null` | `ok_subject_evm`, `ok_subject_evm_extra`, `ok_subject_unknown_kind`, `ok_subject_hash_note` |
| `party` | `party_upper`, `party_upper_prefix`, `party_short`, `party_int` | every accepted case |
| `files` an array, possibly empty | `files_object`, `files_null` | `ok_empty_files` |
| file items: object, each of the four members absent, closed, the four members, the index | `file_string`, `file_missing_bytes_index_1`, `file_missing_and_closed` (`name`), `file_missing_sha256`, `file_missing_mediatype`, `file_closed`, `file_closed_sixth_member`, `file_name_empty`, `file_name_int`, `file_sha_short`, `file_sha_upper`, `file_sha_upper_prefix`, `file_bytes_string`, `file_bytes_bool`, `file_mediatype_empty`, `file_mediatype_null`, `file_order_index_2` | `ok_name_space_bytes_zero`, `ok_max_bytes_tilde`, `ok_repeated_items`, `ok_bytes_zero_any_digest` |
| the optional `zikaron` member: object, exactly four members, each form, the index | `zikaron_null`, `zikaron_array`, `zikaron_missing_tx`, `zikaron_extra_member`, `zikaron_root_short`, `zikaron_root_upper`, `zikaron_root_upper_prefix`, `zikaron_chain_string`, `zikaron_chain_bool`, `zikaron_tx_hex20`, `zikaron_tx_upper_prefix`, `zikaron_entry_odd`, `zikaron_entry_upper`, `zikaron_entry_no_prefix`, `zikaron_entry_upper_prefix` (`0X` over lowercase digits; the spelling is this law's own), `zikaron_entry_int`, `zikaron_index_1` | `ok_zikaron_full`, `ok_zikaron_entry_empty`, `ok_zikaron_some_items`, `ok_zikaron_chain_zero` |
| `note_md` | `note_int`, `note_null` | `ok_full`, `ok_note_empty` |
| §2.3 order, every adjacent pair at the root and inside an item | `canon_root_array_not_canonical`, `canon_root_string_trailing_newline` (`canonical(b)` before the root's type), `missing_and_extra`, `order_closed_before_spec`, `order_spec_before_subject`, `order_spec_v1_near_before_subject`, `spec_and_party`, `order_subject_before_party`, `order_party_before_files`, `note_after_files`, `file_missing_and_closed`, `file_order_closed_before_name`, `file_order_closed_before_zikaron`, `file_order_name_before_sha`, `file_order_sha_before_bytes`, `file_order_bytes_before_mediatype`, `file_order_mediatype_before_zikaron`, `file_order_zikaron_before_note`, `file_order_first_faulting_element` | |

### `digest`

`text`, `empty` (the empty byte string), `binary`.

### §3.2 the recipient form (`recipient-check`)

A passing case answers `{"ok":true}`.

| boundary | fails | passes |
|---|---|---|
| the form's shape, any payload | | `good`, `zero`, `ones` |
| the checksum verifies under BIP-173's constant | `checksum` (last character), `checksum_first`, `payload_flip`, `data_all_q`, `bech32m` (BIP-350's constant) | `good` |
| the count of characters, tested for itself | `short_by_one`, `long_by_one` (the checksum failing too); `one_group_fewer_checksum_ok`, `one_group_more_checksum_ok`, `one_byte_fewer_checksum_ok`, `one_byte_more_checksum_ok` (well-spelled Bech32 strings of the form's human-readable part, the checksum verifying); `twice` | `good` |
| the two padding bits are zero, each bit | `padding_bit_0`, `padding_bit_1`, the checksum verifying in each | `lowest_payload_bit` (the bit above the padding set), `ones` |
| lowercase | `upper`, `mixed_case` (one letter of the data part in uppercase, the checksum verifying over the lowercased string), `upper_hrp` (the data part as it was) | `good` |
| the separator after the human-readable part | `no_separator`, `prefix_alone` | `good` |
| the Bech32 alphabet | `alphabet_b`, `alphabet_1`, `alphabet_i`, `alphabet_o` | `good` |
| every character at or below U+007E | `above_007e` (U+00E9 in place of one character, the count of characters the form's), `del` (U+007F) | `good` |
| nothing before or after | `leading_space`, `trailing_newline` | `good` |

| boundary beside the form | witnesses |
|---|---|
| the recipient of `courtevidence/1` is outside the form, however it begins | fails: `v1_good`, `v1_zero`, `v1_ones`, `v1_data_begins_pq` (sixty-two characters beginning `age1pq`), each a string that law's form accepts |
| the human-readable part is `age1pq`, under a checksum that verifies for the part the string carries | fails: `hrp_age_1216` (`age` over 1,216 bytes), `hrp_age1pq_32` (`age1pq` over 32 bytes), `hrp_age1pp` (1,959 characters), `hrp_age1p`, `hrp_age1pqq`, `hrp_pq`, `hrp_age1tagpq`, `hrp_age1tagpq_its_own_payload`, `hrp_age1tag`, `hrp_age_secret_key`, `hrp_age_secret_key_pq` |
| the separator is the string's seventh character, its last `1` | fails: `first_one_split` (1,959 characters beginning `age1pq`, a Bech32 string of the part `age` whose data part begins `pq`), `no_separator`; passes: `good` (a reader that splits at the first `1` refuses it) |
| the checksum is computed over the expansion of `age1pq` | fails: `checksum_for_age` (the form's shape, the checksum computed over the expansion of `age`) |
| no string at all | fails: `empty`, `age`, `one`, `recipient-check -h` |

### §1 and §2 additions of the 2026-10-16 revision

| boundary | fails | passes |
|---|---|---|
| the `evm` table's members, each form and each absence (`galeed/1` §6.3 via §2.3); `kind` compared bytewise | `subject_evm_chain_string`, `subject_evm_contract_hex32`, `subject_evm_codehash_hex20`, `subject_evm_id_int`, `subject_evm_missing_chain`, `subject_evm_missing_contract`, `subject_evm_missing_codehash`, `subject_evm_missing_id` | `ok_subject_evm`, `subject_kind_evm_upper` |
| an extra `_md` member of a closed table opens a prose subtree and the closure refuses it under its own token | `root_extra_md_control`, `file_extra_md_control`, `zikaron_extra_md_control` | `ok_subject_prose_subtree` (the one open table, a `subjectRef`, admits it) |
| HARNESS: `-h` as a recipient argument, a file named `--`, a recipient argument of 1,959 bytes | | `recipient-check -h` (`E_RECIPIENT`), `check --`, `good` |

### §4 the pick (`pick-recipient`)

| boundary | witnesses |
|---|---|
| §4.1 `unread`: the file the reader refuses, a root that is not an object, a root outside hex20, a member absent, an entry outside the transport spelling, a basis outside `galeed/1` §9.4, a record the basis does not reach | `unread_unreadable`, `unread_root_array`, `unread_root_upper`, `unread_basis_absent`, `unread_entry_0X`, `unread_basis_member`, `unread_record_unreached` |
| §4.1 bindings: lineage, successor key (carried by the root in the second it handed off and by itself; carried by the root after its retirement, `galeed/1` §7.4, no binding), the retired key's own binding after its retirement (no binding), the successor's key as root, excluded judge (carried by itself and by the root), malformed bytes (by a stranger, by the root), duplicates collapse, order at equal seq (both orders), a binding carried only by a VOID record (no hole, the earlier binding picked), a binding carried only by an UNPROVEN record and a binding whose counted record carries nothing (each a hole, rule 3), an UNPROVEN record of a hash the ledger holds (no hole), a stranger's UNPROVEN record (discarded, no hole), a recipient carrying a quotation mark and a backslash, a binding at seq 2^53 - 1 | `one`, `lineage_successor`, `lineage_successor_own_anchor`, `successor_binding_carried_by_retired_root`, `retired_key_binding_after_retirement`, `root_is_current_key`, `excluded_other_judge`, `excluded_other_judge_carried_by_root`, `malformed_ignored`, `malformed_carried_by_root_broken`, `duplicates_collapse`, `fork`, `fork_order_small_effective_first`, `fork_order_large_effective_first`, `candidates_order`, `binding_carried_by_void_record`, `binding_carried_by_unproven_record`, `binding_hash_only_gap`, `unproven_record_hash_also_counted_no_hole`, `unproven_record_of_stranger_discarded_no_hole`, `recipient_with_quote_and_backslash`, `binding_at_max_seq` |
| `recipientForm` true and false; a binding outside the form at the top above a formed one (no fall-through) | `one` (true), `recipient_outside_form`, `outside_form_at_top`, `recipient_with_quote_and_backslash` |
| §4.1 reads §3.2 whole: every `recipient-check` witness whose argument is a `galeed/1` token is also published as the recipient of a ledger's one binding, `recipientForm` true where the argument case passes and false where it fails; the generator derives the cases from the one list, so each boundary of the §3.2 tables is witnessed in the flag as in the answer | `binding_<name>` for every argument witness of the §3.2 tables (`binding_good`, `binding_mixed_case`, `binding_padding_bit_0`, `binding_v1_good`, and the rest); `recipient-check -h`, a case of the argument list, and the five that are no tokens and stand in no entry (`above_007e`, `del`, `leading_space`, `trailing_newline`, `empty`) are witnessed in the answer alone |
| a binding that carries the recipient of `courtevidence/1` occupies its position like any other: at the top above a formed binding, below one, in a fork with one, in a list beside one; such a recipient beginning `age1pq` | `v1_recipient_at_top`, `formed_at_top_above_v1_recipient`, `fork_formed_and_v1_recipient`, `gap_list_flags`, `v1_recipient_begins_age1pq` |
| rule 1 `none` | `none`, `none_empty`, `empty_anchor_set_none`, `basis_covers_no_chain_none` |
| rule 2 `fork`: two bindings, a binding and a non-binding, shared-prev equivocations whose position equals `top` | `fork`, `fork_with_annotation`, `shared_prev_same_seq_at_top`, `shared_prev_position_is_smaller_seq`, `shared_prev_below_top_after_bindings` |
| `top` among the bindings only; an equivocation above `top`, a shared-prev pair straddling `top`, a shared-prev pair whose upper entry is the top binding | `equivocation_above_top`, `shared_prev_pair_straddling_top`, `shared_prev_upper_entry_is_top_binding` |
| §4.1 with `galeed/1` §7.4: a key retires at the smallest block time, on any chain, of a record carrying its succession or migration, whatever the sender and the verdict (the root's VOID and UNPROVEN records, a stranger's counted record); a record of its own second carrying no bytes, another key's entry or what the key signed at a position before its handing off counts, and one carrying what it signed at a position after its handing off is discarded, as is every record a second later (`retired_key_binding_certain_broken`, `retired_key_binding_after_hole_gap`: `none`; `root_binding_carried_by_successor_same_second`: the same binding on the successor's record, a ledger entry); a migration closes the ledger and new-law bytes after it are discarded, and a migration first carried before the last binding leaves that binding out for good | `skew_succession_void_on_another_chain_earlier`, `skew_succession_counted_on_another_chain_earlier`, `skew_succession_strangers_record_on_another_chain_earlier`, `skew_succession_unproven_on_another_chain_earlier`, `migration_first_carried_void_on_another_chain_earlier`, `skew_successor_reanchors_binding`, `migration_closed_ledger_one`, `migration_binding_above_same_second`, `migration_binding_above_later`, `migration_new_law_genesis_same_second`, `migration_new_law_genesis_later`, `retired_root_unproven_commitment_after`, `retired_root_unproven_commitment_same_second`, `retired_root_hash_only_commitment_after`, `retired_root_hash_only_commitment_same_second`, `root_binding_anchored_after_its_retirement`, `root_binding_reanchored_by_successor` |
| rule 3 `gap`: a SEQ_GAP anywhere (below, above `top`), a MISSING hash the scan never read (a counted record carrying nothing, at any position), an UNPROVEN row whose hash is no ledger entry; before `broken`; a shared-prev pair not at `top` beside a hole | `gap`, `genesis_not_carried`, `candidates_order`, `equivocation_below_top_with_gap`, `hole_above_top`, `binding_hash_only_gap`, `missing_hash_above_top_is_hole`, `binding_carried_by_unproven_record`, `shared_prev_pair_then_gap` |
| rule 3 no hole: bytes the scan read and found to be no entry (`MALFORMED` carried by the root, `EXCLUDED` carried by the root) leave no hole and fall to rule 4; an UNPROVEN row whose hash is a MALFORMED or an EXCLUDED row is no hole | `malformed_carried_by_root_broken`, `ledger_binding_beside_root_carried_stranger_entry`, `excluded_other_judge_carried_by_root`, `unproven_junk_no_hole`, `unproven_stranger_entry_no_hole` |
| rule 3 hole: a MISSING or UNPROVEN hash whose bytes ride only in records that did not count or that the trim of `galeed/1` §8.1 discarded (a VOID carrier, a stranger's carrier, the retired root's carrier, beside the same carrier at the root's retirement second, where the binding is an entry); a middle binding carried only by a VOID record (a SEQ_GAP); a VOID-carried later binding beside an UNPROVEN no-bytes record of its hash | `missing_bytes_only_in_void_carrier_hole`, `missing_bytes_only_in_discarded_carrier_hole`, `missing_bytes_only_in_retired_root_record_after`, `missing_bytes_only_in_retired_root_record_same_second`, `unproven_nobytes_bytes_only_in_retired_root_record_after`, `unproven_nobytes_bytes_only_in_retired_root_record_same_second`, `middle_binding_void_only_gap`, `void_bytes_beside_unproven_nobytes_gap` |
| rule 3 no hole beside a MISSING row: the bytes under a counted no-bytes record's hash are MALFORMED or EXCLUDED in a discarded or VOID carrier, so GAPS and `one` stand together, and carried at the retirement's second by a counted record of the root they are rule 4's hard finding; a later binding whose bytes only VOID or discarded records carry is no act and no hole | `missing_malformed_bytes_in_discarded_carrier_no_hole`, `missing_malformed_bytes_in_void_carrier_no_hole`, `missing_foreign_entry_in_discarded_carrier_no_hole`, `missing_malformed_bytes_in_retired_root_record_after`, `missing_malformed_bytes_in_retired_root_record_same_second`, `missing_foreign_entry_in_retired_root_record_after`, `missing_foreign_entry_in_retired_root_record_same_second`, `void_and_discarded_carriers_of_a_later_binding` |
| no hole: a later binding relayed only by a stranger's discarded record; a VOID record carrying nothing; the same VOID-only later binding below a counted annotation is limb 1's hole (`gap`) | `top_binding_relayed_by_stranger_only`, `void_record_carrying_nothing_no_hole`, `void_only_later_binding_below_counted_annotation_gap` |
| the successor as root where its ledger holds no binding: `none` (nothing signed, COMPLETE; an annotation alone, GAPS, rule 1 answering before rule 3; its binding relayed only by the root's key, every record discarded) | `successor_root_signed_nothing`, `successor_root_signed_only_annotation`, `successor_root_binding_relayed_by_root_only` |
| rule 4 `broken`: PREV_MISMATCH, an equivocation below `top`, a certain AUTHORITY_MISMATCH, ROOT_MISMATCH alone, CARRIED_MALFORMED | `broken_prev`, `equivocation_below_top`, `root_binding_carried_by_successor_same_second`, `root_mismatch_alone_broken`, `malformed_carried_by_root_broken`, `ledger_binding_beside_root_carried_stranger_entry` |
| rule 2 before rule 3 | `fork_over_gap` |
| rule 5 `one`, `effective` read by nothing, extra body members | `one`, `one_unordered_records`, `extra_body_members` |

### HARNESS-EVIDENCE2

Transport digits of either case (`upper_digits_ok`), an escaped entry
(`escaped_entry`), an unreadable audit path, a directory in a path's place
for every command that reads a path (`check manifests`, `digest files`,
`pick-recipient audits`), argument counts for every command, no command, an
unknown command; every refusal of the audit input itself is the law's
`unread` and never misuse.
