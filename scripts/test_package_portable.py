"""Exercise packaging with temporary build outputs, never the user's delivery."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from package_portable import package
from cargo_output import configured_target, resolve_output


class CargoOutputTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix='lexique-cargo-config-')
        self.addCleanup(self.temporary.cleanup)
        self.directory = Path(self.temporary.name).resolve()
        self.root = self.directory / 'project'
        self.root.mkdir()
        shutil.copyfile(Path(__file__).resolve().parent.parent / 'rust-toolchain.toml', self.root / 'rust-toolchain.toml')
        self.enterContext(patch.dict(os.environ, {'CARGO_HOME': str(self.directory / 'home')}))
        os.environ.pop('CARGO_BUILD_TARGET', None)
        os.environ.pop('CARGO_TARGET_DIR', None)
        (self.root / 'Cargo.toml').write_text('[package]\nname="cargo-output-fixture"\nversion="0.1.0"\nedition="2021"\n')
        (self.root / 'src').mkdir()
        (self.root / 'src/main.rs').write_text('fn main() {}')

    def config(self, directory, value, name='config.toml'):
        directory.mkdir(parents=True, exist_ok=True)
        (directory / name).write_text(f'[build]\ntarget={value}\n')

    def test_cargo_home_ancestor_and_extensionless_config_precedence(self):
        self.config(self.directory / 'home', '"x86_64-pc-windows-msvc"')
        self.assertEqual(configured_target(self.root), 'x86_64-pc-windows-msvc')
        self.config(self.directory / '.cargo', '"aarch64-pc-windows-msvc"')
        self.assertEqual(configured_target(self.root), 'aarch64-pc-windows-msvc')
        self.config(self.root / '.cargo', '"x86_64-apple-darwin"')
        self.config(self.root / '.cargo', '"aarch64-apple-darwin"', name='config')
        self.assertEqual(configured_target(self.root), 'aarch64-apple-darwin')

    def test_single_target_array_and_explicit_environment_overrides(self):
        self.config(self.root / '.cargo', '["x86_64-pc-windows-msvc"]')
        self.assertEqual(resolve_output(self.root, None, 'dev')['target'], 'x86_64-pc-windows-msvc')
        self.config(self.root / '.cargo', '["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"]')
        with self.assertRaisesRegex(ValueError, 'one Cargo target'):
            resolve_output(self.root, None, 'release')
        with patch.dict(os.environ, {'CARGO_BUILD_TARGET': 'x86_64-apple-darwin'}):
            self.assertEqual(resolve_output(self.root, None, 'release')['target'], 'x86_64-apple-darwin')
            layout = resolve_output(self.root, 'aarch64-apple-darwin', 'release')
            self.assertEqual(Path(layout['directory']), self.root / 'target/aarch64-apple-darwin/release')

    def test_ancestor_cargo_home_does_not_duplicate_single_target_array(self):
        home = self.directory / '.cargo'
        self.config(home, '["x86_64-pc-windows-msvc"]')
        with patch.dict(os.environ, {'CARGO_HOME': str(home)}):
            layout = resolve_output(self.root, None, 'release')
        self.assertEqual(Path(layout['directory']), self.root / 'target/x86_64-pc-windows-msvc/release')


class PortableTests(unittest.TestCase):
    def test_authoritative_core_version_is_included_in_the_portable_archive(self):
        report = json.loads((self.root / "target/desktop-core-pilot/report.json").read_bytes())
        report["content_version"] = "core-source-304-v1"
        report["authoritative_scope"] = {"source_version": "core-source-304-v1"}
        payload = json.dumps(report).encode()
        self.write("target/desktop-core-pilot/report.json", payload)
        self.write("target/release/dictionary/core-pilot-79/report.json", payload)
        result = package(self.root)
        with zipfile.ZipFile(result["archive"]) as zipped:
            bundled = json.loads(zipped.read(self.name + "/dictionary/core-pilot-79/report.json"))
            self.assertEqual(bundled["content_version"], "core-source-304-v1")
            self.assertIn(self.name + "/dictionary/core-pilot-79/builtin-cefr.json", zipped.namelist())

    def test_unsupported_core_version_is_rejected_before_packaging(self):
        report = json.loads((self.root / "target/desktop-core-pilot/report.json").read_bytes())
        report["content_version"] = "unsupported-core"
        payload = json.dumps(report).encode()
        self.write("target/desktop-core-pilot/report.json", payload)
        self.write("target/release/dictionary/core-pilot-79/report.json", payload)
        with self.assertRaisesRegex(ValueError, "Prepared core report"):
            package(self.root)
        self.assertFalse(self.output.exists())

    def test_core_content_and_notices_are_included_in_the_portable_archive(self):
        report = json.loads((self.root / "target/desktop-core-pilot/report.json").read_bytes())
        report["content"] = {"version": "core-content-303-v1", "sense_count": 32}
        for name in ("core-content.json", "CORE-CONTENT-README.md", "CORE-CONTENT-NOTICES.md"):
            data = f"Core content material: {name}".encode()
            self.write(f"target/release/dictionary/core-pilot-79/{name}", data)
            report["inputs"][name] = hashlib.sha256(data).hexdigest()
        payload = json.dumps(report).encode()
        self.write("target/desktop-core-pilot/report.json", payload)
        self.write("target/release/dictionary/core-pilot-79/report.json", payload)
        result = package(self.root)
        with zipfile.ZipFile(result["archive"]) as zipped:
            self.assertEqual(zipped.read(self.name + "/dictionary/core-pilot-79/CORE-CONTENT-NOTICES.md"),
                             b"Core content material: CORE-CONTENT-NOTICES.md")
            self.assertIn(self.name + "/dictionary/core-pilot-79/core-content.json", zipped.namelist())

    def test_release_variant_requires_matching_resources(self):
        with self.assertRaises(ValueError):
            package(Path('unused'), variant='full')
        with self.assertRaises(ValueError):
            package(Path('unused'), speech_bundle=Path('bundle'), speech_encoder=Path('encoder'), speech_sources=Path('sources'), variant='lite')

    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        shutil.copyfile(Path(__file__).resolve().parent.parent / 'rust-toolchain.toml', self.root / 'rust-toolchain.toml')
        self.enterContext(patch.dict(os.environ))
        os.environ.pop('CARGO_TARGET_DIR', None)
        os.environ.pop('CARGO_BUILD_TARGET', None)
        self.write('Cargo.toml', b'[package]\nname="portable-fixture"\nversion="0.1.0"\nedition="2021"\n')
        self.write('src/main.rs', b'fn main() {}')
        self.name = "Lexique-0.1.0-windows-x64-portable"
        self.output = self.root / "target/portable"
        binary = bytearray(256)
        binary[:2] = b"MZ"
        struct.pack_into("<I", binary, 0x3C, 0x80)
        binary[0x80:0x84] = b"PE\0\0"
        struct.pack_into("<H", binary, 0x84, 0x8664)
        self.write("target/release/lexique-desktop.exe", binary)
        self.write("target/release/dictionary/dictionary.sqlite3", b"verified dictionary")
        self.write("target/release/conjugation/conjugation.sqlite3", b"verified conjugation")
        self.write("target/release/conjugation/LICENSE-LGPLLR", b"source forms license")
        self.write("target/release/conjugation/grammalecte-2.3.0/LICENSE-GPL3", b"metadata license")
        self.write("target/release/frequency/frequency.sqlite3", b"verified frequency")
        self.write("target/release/frequency/COPYING", b"frequency data license")
        self.write("target/release/frequency/frequency_sample.py", b"frequency converter source")
        self.write("target/desktop-frequency-v1/report.json", json.dumps({
            "sqlite_sha256": hashlib.sha256(b"verified frequency").hexdigest(),
            "inputs": {"COPYING": hashlib.sha256(b"frequency data license").hexdigest(),
                       "frequency_sample.py": hashlib.sha256(b"frequency converter source").hexdigest()},
        }).encode())
        self.write("target/desktop-conjugation-v6-stats/report.json", json.dumps({
            "sqlite_sha256": hashlib.sha256(b"verified conjugation").hexdigest(),
        }).encode())
        self.write("target/desktop-dictionary-sample/report.json", json.dumps({
            "sqlite_sha256": hashlib.sha256(b"verified dictionary").hexdigest(),
        }).encode())
        core_materials = ("COPYING", "core_pilot.py", "coverage.json", "builtin-cefr.json", "curated-inputs.json",
                          "field-review.json", "input-checksums.json", "lexique-provenance.json", "noun-genders.json",
                          "LEXIQUE-UPSTREAM-README.txt", "LICENSE-MIT", "MEMBERSHIP-NOTICES.txt",
                          "NOTICES.md", "README.md", "scope-manifest.csv",
                          "selected-source-context.json", "selected-source-excerpts.json", "LICENSE-FranceTerme.pdf")
        self.write("target/release/dictionary/core-pilot-79/core.sqlite3", b"reviewed core dictionary")
        core_inputs = {}
        for filename in core_materials:
            data = f"Reviewed core material: {filename}".encode()
            self.write(f"target/release/dictionary/core-pilot-79/{filename}", data)
            core_inputs[filename] = hashlib.sha256(data).hexdigest()
        core_report = json.dumps({
            "format_version": 2, "content_version": "core-162-v1+gender-2",
            "sqlite_sha256": hashlib.sha256(b"reviewed core dictionary").hexdigest(),
            "sqlite_bytes": len(b"reviewed core dictionary"), "inputs": core_inputs,
            "admission": {"accepted_groups": 4062, "remaining_unaccepted_groups": 25,
                          "annotation_exception_groups": 25, "approved_specialist_exception_groups": 3},
        }).encode()
        self.write("target/desktop-core-pilot/report.json", core_report)
        self.write("target/release/dictionary/core-pilot-79/report.json", core_report)
        self.write("apps/desktop/src-tauri/tauri.conf.json", b'{"version":"0.1.0"}')
        self.write("resources/freedict-fra-zho-2025.11.23/COPYING", b"original resource license")
        self.write("resources/tesseract-fra/README.md", b"fixed offline OCR sources")
        self.write("resources/tesseract-fra/licenses/tessdata-fast.txt", b"French OCR model license")
        self.write("resources/tesseract-fra/licenses/native/image.txt", b"native image license")
        self.write("resources/tesseract-fra/fra.traineddata", b"model embedded in the executable")
        self.write("resources/mdictlib-0.2.8/README.md", b"fixed MDX parser sources")
        self.write("resources/mdictlib-0.2.8/licenses/mdictlib-0.2.8.txt", b"MDX parser license")
        self.write("resources/backup-dependencies/README.md", b"Pinned backup dependency provenance")
        self.write("resources/backup-dependencies/zip-9.5.1/LICENSE", b"Original ZIP license")
        self.write("resources/backup-dependencies/cfg_aliases-0.2.2/NOTICES.md", b"Original transitive notices")
        repository = Path(__file__).resolve().parents[1]
        for name in ("freedict-fra-eng-mdx-0.4.1", "freedict-fra-eng-0.4.1"):
            shutil.copytree(repository / "resources" / name, self.root / "resources" / name)
        shutil.copytree(repository / "resources/freedict-fra-eng-0.4.1",
                        self.root / "target/release/conjugation/freedict-fra-eng-0.4.1")
        self.write("scripts/freedict_mdx.py", (repository / "scripts/freedict_mdx.py").read_bytes())
        self.write("LICENSE", b"project license")
        for data in (b"verified dictionary", b"reviewed core dictionary", b"verified conjugation", b"verified frequency"):
            binary.extend(hashlib.sha256(data).hexdigest().encode("ascii"))
        self.write("target/release/lexique-desktop.exe", binary)

    def write(self, name, content):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)

    def files(self):
        return {p.relative_to(self.root).as_posix(): p.read_bytes()
                for p in self.root.rglob("*") if p.is_file()}

    def test_external_final_directory_packages_the_selected_target_and_profile(self):
        with tempfile.TemporaryDirectory(prefix='lexique-external outputs-') as temporary:
            external = Path(temporary)
            shutil.copytree(self.root / 'target/release', external / 'x86_64-pc-windows-msvc/debug')
            with patch.dict(os.environ, {'CARGO_TARGET_DIR': str(external)}):
                result = package(self.root, target='x86_64-pc-windows-msvc', profile='dev')
            with zipfile.ZipFile(result['archive']) as zipped:
                self.assertEqual(zipped.read(self.name + '/Lexique.exe'),
                                 (external / 'x86_64-pc-windows-msvc/debug/lexique-desktop.exe').read_bytes())
                self.assertEqual(zipped.read(self.name + '/dictionary/dictionary.sqlite3'), b'verified dictionary')
                self.assertEqual(zipped.read(self.name + '/frequency/frequency.sqlite3'), b'verified frequency')
            self.assertTrue((self.root / 'target/desktop-core-pilot/report.json').is_file())

    def test_missing_external_application_does_not_fall_back_to_local_release(self):
        with tempfile.TemporaryDirectory(prefix='lexique-missing-output-') as temporary:
            with patch.dict(os.environ, {'CARGO_TARGET_DIR': temporary}):
                with self.assertRaises(FileNotFoundError):
                    package(self.root)
            self.assertFalse(self.output.exists())

    def test_explicit_final_directory_overrides_environment_and_checks_arm64_binary(self):
        with tempfile.TemporaryDirectory(prefix='lexique-arm64 outputs-') as temporary:
            external = Path(temporary)
            final = external / 'aarch64-pc-windows-msvc/release'
            shutil.copytree(self.root / 'target/release', final)
            executable = final / 'lexique-desktop.exe'
            binary = bytearray(executable.read_bytes())
            struct.pack_into('<H', binary, 0x84, 0xAA64)
            executable.write_bytes(binary)
            with patch.dict(os.environ, {'CARGO_TARGET_DIR': str(self.root / 'wrong-output')}):
                result = package(self.root, architecture='arm64', target_directory=external)
            with zipfile.ZipFile(result['archive']) as zipped:
                self.assertEqual(zipped.read('Lexique-0.1.0-windows-arm64-portable/Lexique.exe'), binary)

    def test_requested_target_must_match_package_architecture(self):
        with self.assertRaisesRegex(ValueError, 'does not match Windows x64'):
            package(self.root, target='aarch64-pc-windows-msvc')
        self.assertFalse(self.output.exists())

    def test_cargo_configured_target_packages_its_architecture_directory(self):
        final = self.root / 'configured-output/x86_64-pc-windows-msvc/release'
        shutil.copytree(self.root / 'target/release', final)
        self.write('.cargo/config.toml', b'[build]\ntarget-dir="configured-output"\ntarget="x86_64-pc-windows-msvc"\n')
        result = package(self.root)
        with zipfile.ZipFile(result['archive']) as zipped:
            self.assertEqual(zipped.read(self.name + '/Lexique.exe'), (final / 'lexique-desktop.exe').read_bytes())

    def test_configured_target_must_match_package_architecture(self):
        self.write('.cargo/config.toml', b'[build]\ntarget="aarch64-pc-windows-msvc"\n')
        with self.assertRaisesRegex(ValueError, 'does not match Windows x64'):
            package(self.root)
        self.assertFalse(self.output.exists())

    def test_unsupported_profiles_preserve_package_inputs(self):
        before = self.files()
        for profile in ('test', 'bench'):
            with self.subTest(profile=profile):
                with self.assertRaisesRegex(ValueError, 'Tauri.*profile'):
                    package(self.root, profile=profile)
                self.assertEqual(self.files(), before)

    def test_stale_executable_checksums_prevent_delivery(self):
        executable = self.root / "target/release/lexique-desktop.exe"
        binary = executable.read_bytes()
        for index, data in enumerate((b"verified dictionary", b"reviewed core dictionary", b"verified conjugation", b"verified frequency")):
            with self.subTest(resource=data):
                output = self.root / f"target/stale-{index}"
                checksum = hashlib.sha256(data).hexdigest().encode("ascii")
                executable.write_bytes(binary.replace(checksum, b"0" * 64))
                with self.assertRaisesRegex(ValueError, "Executable .* checksum differs"):
                    package(self.root, output_directory=output)
                self.assertFalse(output.exists())
                executable.write_bytes(binary)

    def test_reviewed_core_and_offline_materials_are_delivered_without_unrelated_files(self):
        self.write("target/release/dictionary/core-pilot-79/private-extra.txt", b"unrelated private input")
        result = package(self.root)
        report = json.loads((self.root / "target/desktop-core-pilot/report.json").read_text())
        with zipfile.ZipFile(result["archive"]) as zipped:
            prefix = self.name + "/dictionary/core-pilot-79/"
            expected = {"core.sqlite3", "report.json", *report["inputs"]}
            self.assertEqual({path.removeprefix(prefix) for path in zipped.namelist()
                              if path.startswith(prefix)}, expected)
            self.assertEqual(zipped.read(prefix + "core.sqlite3"), b"reviewed core dictionary")
            for filename, digest in report["inputs"].items():
                self.assertEqual(hashlib.sha256(zipped.read(prefix + filename)).hexdigest(), digest)
            description = zipped.read(self.name + "/README.txt").decode("utf-8")
            self.assertIn("4,062 of 4,087", description)
            self.assertIn("25 groups remain unaccepted", description)
            self.assertIn("25 approved zero-field annotations", description)
            self.assertIn("3 specialist senses", description)
            self.assertIn("dictionary/core-pilot-79/", description)
            self.assertIn("LICENSE-FranceTerme.pdf", description)
            self.assertIn("Licence Ouverte 1.0", description)
            self.assertEqual(result["installed_bytes"], sum(info.file_size for info in zipped.infolist()))
            self.assertEqual(
                result["core_installed_bytes"],
                sum(info.file_size for info in zipped.infolist() if info.filename.startswith(prefix)),
            )

    def test_missing_or_changed_core_resource_and_notices_prevent_delivery(self):
        core = self.root / "target/release/dictionary/core-pilot-79"
        for filename in ("core.sqlite3", "COPYING", "LICENSE-FranceTerme.pdf", "curated-inputs.json", "NOTICES.md", "report.json"):
            path = core / filename
            original = path.read_bytes()
            for replacement in (None, b"unexpected core material"):
                with self.subTest(filename=filename, missing=replacement is None):
                    if replacement is None:
                        path.unlink()
                    else:
                        path.write_bytes(replacement)
                    before = self.files()
                    with self.assertRaises((ValueError, FileNotFoundError)):
                        package(self.root)
                    self.assertEqual(self.files(), before)
                    self.assertFalse(self.output.exists())
                    path.write_bytes(original)

    def test_core_report_cannot_omit_materials_or_select_arbitrary_paths(self):
        prepared = self.root / "target/desktop-core-pilot/report.json"
        bundled = self.root / "target/release/dictionary/core-pilot-79/report.json"
        original = prepared.read_bytes()
        for filename in ("COPYING", "../../private.txt"):
            with self.subTest(filename=filename):
                report = json.loads(original)
                report["inputs"].pop("COPYING")
                if filename != "COPYING":
                    report["inputs"][filename] = hashlib.sha256(b"private").hexdigest()
                data = json.dumps(report).encode()
                prepared.write_bytes(data)
                bundled.write_bytes(data)
                before = self.files()
                with self.assertRaisesRegex(ValueError, "core.*materials"):
                    package(self.root)
                self.assertEqual(self.files(), before)
                self.assertFalse(self.output.exists())

    def test_backup_dependency_notices_are_delivered_unchanged(self):
        result = package(self.root)
        with zipfile.ZipFile(result["archive"]) as zipped:
            prefix = self.name + "/backup-notices/"
            self.assertEqual(zipped.read(prefix + "README.md"), b"Pinned backup dependency provenance")
            self.assertEqual(zipped.read(prefix + "zip-9.5.1/LICENSE"), b"Original ZIP license")
            self.assertEqual(zipped.read(prefix + "cfg_aliases-0.2.2/NOTICES.md"), b"Original transitive notices")

    def test_archive_hashes_licenses_notes_description_and_excludes_runtime_data(self):
        self.write("target/release/Lexique-data/data/lexique.sqlite3", b"private learning data")
        self.write("Lexique-data/webview/profile", b"private profile")
        before = self.files()
        result = package(self.root)
        archive = Path(result["archive"])
        self.assertEqual(result["sha256"], hashlib.sha256(archive.read_bytes()).hexdigest())
        self.assertEqual(archive.with_suffix(".zip.sha256").read_text().split()[0], result["sha256"])
        with zipfile.ZipFile(archive) as zipped:
            prefix = self.name + "/"
            checksums = json.loads(zipped.read(prefix + "SHA256SUMS.json"))
            self.assertEqual(set(zipped.namelist()), {prefix + p for p in checksums} | {prefix + "SHA256SUMS.json"})
            for path, digest in checksums.items():
                self.assertEqual(hashlib.sha256(zipped.read(prefix + path)).hexdigest(), digest)
            self.assertEqual(zipped.read(prefix + "dictionary/COPYING"), b"original resource license")
            self.assertEqual(zipped.read(prefix + "conjugation/conjugation.sqlite3"), b"verified conjugation")
            self.assertEqual(zipped.read(prefix + "conjugation/grammalecte-2.3.0/LICENSE-GPL3"), b"metadata license")
            self.assertEqual(zipped.read(prefix + "frequency/frequency.sqlite3"), b"verified frequency")
            self.assertEqual(zipped.read(prefix + "frequency/COPYING"), b"frequency data license")
            self.assertEqual(zipped.read(prefix + "frequency/frequency_sample.py"), b"frequency converter source")
            self.assertEqual(zipped.read(prefix + "ocr-notices/README.md"), b"fixed offline OCR sources")
            self.assertEqual(zipped.read(prefix + "ocr-notices/licenses/tessdata-fast.txt"), b"French OCR model license")
            self.assertEqual(zipped.read(prefix + "ocr-notices/licenses/native/image.txt"), b"native image license")
            self.assertEqual(zipped.read(prefix + "mdx-notices/README.md"), b"fixed MDX parser sources")
            self.assertEqual(zipped.read(prefix + "mdx-notices/licenses/mdictlib-0.2.8.txt"), b"MDX parser license")
            bundled = "dictionary/freedict-fra-eng-mdx/"
            metadata = json.loads(zipped.read(prefix + bundled + "manifest.json"))
            self.assertEqual(hashlib.sha256(zipped.read(prefix + bundled + metadata["file"])).hexdigest(), metadata["sha256"])
            self.assertEqual([name for name in zipped.namelist() if name.endswith(".mdx")], [prefix + bundled + metadata["file"]])
            self.assertEqual(zipped.read(prefix + bundled + "COPYING"), zipped.read(prefix + "conjugation/freedict-fra-eng-0.4.1/COPYING"))
            self.assertEqual(zipped.read(prefix + bundled + "AUTHORS"), zipped.read(prefix + "conjugation/freedict-fra-eng-0.4.1/AUTHORS"))
            self.assertIn(prefix + bundled + "README.md", zipped.namelist())
            self.assertIn(prefix + bundled + "freedict_mdx.py", zipped.namelist())
            self.assertEqual(zipped.read(prefix + bundled + "LICENSE-MIT"), b"project license")
            self.assertFalse(any(path.endswith("fra.traineddata") for path in zipped.namelist()))
            self.assertEqual(zipped.read(prefix + "LICENSE"), b"project license")
            self.assertFalse(any("Lexique-data" in path for path in zipped.namelist()))
            description = zipped.read(prefix + "README.txt").decode("utf-8")
            self.assertIn("notes", description)
            self.assertNotIn("not notes", description)
            self.assertIn("scoring", description.lower())
            self.assertIn("Evergreen Standalone Installer", description)
            self.assertIn("https://developer.microsoft.com/microsoft-edge/webview2/", description)
            self.assertIn("does not download, install, or bundle WebView2", description)
            self.assertNotIn("Scoring and a full dictionary are not included", description)
        after = self.files()
        self.assertTrue(all(after[path] == content for path, content in before.items()))

    def test_pre_1980_notice_is_packaged_without_changing_source(self):
        notice = self.root / "resources/mdictlib-0.2.8/licenses/mdictlib-0.2.8.txt"
        os.utime(notice, (0, 0))
        timestamp = notice.stat().st_mtime_ns
        result = package(self.root)
        with zipfile.ZipFile(result["archive"]) as zipped:
            path = self.name + "/mdx-notices/licenses/mdictlib-0.2.8.txt"
            self.assertEqual(zipped.read(path), b"MDX parser license")
            self.assertEqual(zipped.getinfo(path).date_time, (1980, 1, 1, 0, 0, 0))
        self.assertEqual(notice.read_bytes(), b"MDX parser license")
        self.assertEqual(notice.stat().st_mtime_ns, timestamp)

    def test_existing_delivery_archive_or_checksum_is_preserved(self):
        for suffix in ["/keep.txt", ".zip", ".zip.sha256"]:
            with self.subTest(suffix=suffix):
                path = "target/portable/" + self.name + suffix
                self.write(path, b"preserve existing artifact")
                before = self.files()
                with self.assertRaises(FileExistsError):
                    package(self.root)
                self.assertEqual(self.files(), before)
                (self.root / path).unlink()
                if suffix.startswith("/"):
                    (self.output / self.name).rmdir()

    def test_mismatched_dictionary_fails_before_creating_delivery(self):
        self.write("target/release/dictionary/dictionary.sqlite3", b"changed resource")
        before = self.files()
        with self.assertRaisesRegex(ValueError, "dictionary"):
            package(self.root)
        self.assertEqual(self.files(), before)

    def test_mismatched_conjugation_fails_before_creating_delivery(self):
        self.write("target/release/conjugation/conjugation.sqlite3", b"changed conjugation")
        before = self.files()
        with self.assertRaisesRegex(ValueError, "conjugation"):
            package(self.root)
        self.assertEqual(self.files(), before)
        self.assertFalse(self.output.exists())

    def test_mismatched_bundled_mdx_fails_before_creating_delivery(self):
        self.write("resources/freedict-fra-eng-mdx-0.4.1/freedict-fra-eng-0.4.1.mdx", b"changed MDX")
        before = self.files()
        with self.assertRaisesRegex(ValueError, "FreeDict MDX"):
            package(self.root)
        self.assertEqual(self.files(), before)
        self.assertFalse(self.output.exists())

    def test_mismatched_bundled_notice_or_corresponding_source_preserves_inputs(self):
        for name in ("resources/freedict-fra-eng-mdx-0.4.1/COPYING",
                     "target/release/conjugation/freedict-fra-eng-0.4.1/AUTHORS"):
            with self.subTest(name=name):
                path = self.root / name
                original = path.read_bytes()
                path.write_bytes(b"changed notice")
                before = self.files()
                with self.assertRaises(ValueError):
                    package(self.root)
                self.assertEqual(self.files(), before)
                self.assertFalse(self.output.exists())
                path.write_bytes(original)

    def test_invalid_executable_and_wrong_architecture_preserve_inputs(self):
        executable = self.root / "target/release/lexique-desktop.exe"
        original = executable.read_bytes()
        arm64 = bytearray(original)
        struct.pack_into("<H", arm64, 0x84, 0xAA64)
        for binary in [b"invalid" * 40, arm64]:
            with self.subTest(binary=binary[:2]):
                executable.write_bytes(binary)
                before = self.files()
                with self.assertRaises(ValueError):
                    package(self.root)
                self.assertEqual(self.files(), before)
                self.assertFalse(self.output.exists())

    def test_mismatched_frequency_or_notice_fails_before_creating_delivery(self):
        for name in ("frequency.sqlite3", "COPYING", "frequency_sample.py"):
            with self.subTest(name=name):
                path = self.root / "target/release/frequency" / name
                original = path.read_bytes()
                path.write_bytes(b"changed frequency resource")
                before = self.files()
                with self.assertRaisesRegex(ValueError, "frequency"):
                    package(self.root)
                self.assertEqual(self.files(), before)
                self.assertFalse(self.output.exists())
                path.write_bytes(original)

    def test_separate_output_keeps_default_delivery(self):
        self.write("target/portable/" + self.name + ".zip", b"old delivery")
        result = package(self.root, self.root / "new delivery")
        self.assertTrue(Path(result["archive"]).is_file())
        self.assertEqual((self.output / (self.name + ".zip")).read_bytes(), b"old delivery")

    def test_arm64_package_checks_architecture_and_preserves_dictionary(self):
        binary = bytearray((self.root / "target/release/lexique-desktop.exe").read_bytes())
        struct.pack_into("<H", binary, 0x84, 0xAA64)
        self.write("target/aarch64-pc-windows-msvc/release/lexique-desktop.exe", binary)
        self.write("target/aarch64-pc-windows-msvc/release/dictionary/dictionary.sqlite3", b"verified dictionary")
        shutil.copytree(self.root / "target/release/dictionary/core-pilot-79",
                        self.root / "target/aarch64-pc-windows-msvc/release/dictionary/core-pilot-79")
        self.write("target/aarch64-pc-windows-msvc/release/conjugation/conjugation.sqlite3", b"verified conjugation")
        self.write("target/aarch64-pc-windows-msvc/release/conjugation/LICENSE-LGPLLR", b"source forms license")
        self.write("target/aarch64-pc-windows-msvc/release/conjugation/grammalecte-2.3.0/LICENSE-GPL3", b"metadata license")
        shutil.copytree(self.root / "resources/freedict-fra-eng-0.4.1",
                        self.root / "target/aarch64-pc-windows-msvc/release/conjugation/freedict-fra-eng-0.4.1")
        self.write("target/aarch64-pc-windows-msvc/release/frequency/frequency.sqlite3", b"verified frequency")
        self.write("target/aarch64-pc-windows-msvc/release/frequency/COPYING", b"frequency data license")
        self.write("target/aarch64-pc-windows-msvc/release/frequency/frequency_sample.py", b"frequency converter source")
        result = package(self.root, architecture="arm64")
        with zipfile.ZipFile(result["archive"]) as zipped:
            prefix = "Lexique-0.1.0-windows-arm64-portable/"
            self.assertEqual(zipped.read(prefix + "dictionary/dictionary.sqlite3"), b"verified dictionary")
            self.assertEqual(zipped.read(prefix + "dictionary/core-pilot-79/core.sqlite3"), b"reviewed core dictionary")
            self.assertIn("Windows 11 ARM64", zipped.read(prefix + "README.txt").decode("utf-8"))
            self.assertFalse(any("Lexique-data/" in name for name in zipped.namelist()))

    def test_arm64_rejects_x64_binary_without_creating_delivery(self):
        binary = (self.root / "target/release/lexique-desktop.exe").read_bytes()
        self.write("target/aarch64-pc-windows-msvc/release/lexique-desktop.exe", binary)
        before = self.files()
        with self.assertRaisesRegex(ValueError, "arm64"):
            package(self.root, architecture="arm64")
        self.assertEqual(self.files(), before)
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
