import os
import subprocess
import tempfile
import unittest
from pathlib import Path


# SHELL_BIN lets you point the tests at a different compiled shell executable.
PROJECT_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_BINARY_NAME = "rust.exe" if os.name == "nt" else "rust"
BINARY = Path(
    os.environ.get(
        "SHELL_BIN",
        str(PROJECT_ROOT / "target" / "debug" / DEFAULT_BINARY_NAME),
    )
).expanduser().resolve()


class ShellIntegrationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Fail early with a useful message if the executable hasn't been built or selected.
        if not BINARY.is_file():
            raise FileNotFoundError(
                f"Shell binary not found: {BINARY}\n"
                "Build it with `cargo build`, or set the SHELL_BIN environment variable."
            )

    def run_shell(self, directory, *commands):
        # Send commands through stdin to test the compiled shell as a separate process.
        # Add exit so the shell terminates after it has processed the test commands.
        script = "\n".join((*commands, "exit", ""))

        result = subprocess.run(
            [str(BINARY)],
            input=script,
            text=True,
            capture_output=True,
            cwd=directory,
            timeout=15,
        )

        # A nonzero shell exit usually indicates a startup or runtime failure.
        self.assertEqual(
            result.returncode,
            0,
            f"Shell exited with an error.\n"
            f"stdout:\n{result.stdout}\n"
            f"stderr:\n{result.stderr}",
        )
        return result

    def test_pwd_prints_current_directory(self):
        # A temporary working folder keeps this test independent of the project files.
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            result = self.run_shell(directory, "pwd")

            self.assertEqual(
                Path(result.stdout.strip()).resolve(),
                directory.resolve(),
            )

    def test_cd_and_chaining_change_directory(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            child = directory / "child"
            child.mkdir()

            # Verify cd changes the shell directory before the next chained command runs.
            result = self.run_shell(directory, "cd child ; pwd")

            self.assertEqual(
                Path(result.stdout.strip()).resolve(),
                child.resolve(),
            )

    def test_ls_lists_current_directory(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / "sample.txt").write_text("sample", encoding="utf-8")

            result = self.run_shell(directory, "ls")

            self.assertIn("sample.txt", result.stdout.splitlines())

    def test_ls_lists_a_file_argument(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / "sample.txt").write_text("sample", encoding="utf-8")

            result = self.run_shell(directory, "ls sample.txt")

            self.assertEqual(result.stdout.strip(), "sample.txt")

    def test_alias_runs_its_replacement_command(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            folder = directory / "sub"
            folder.mkdir()
            (folder / "inside.txt").write_text("sample", encoding="utf-8")

            # Define ll as ls, then check that ll runs the replacement command.
            result = self.run_shell(directory, "alias ll ls", "ll sub")

            self.assertIn("inside.txt", result.stdout.splitlines())

    def test_alias_lists_defined_aliases(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            result = self.run_shell(directory, "alias ll ls", "alias")

            self.assertIn("ll='ls'", result.stdout)

    def test_builtin_stdout_and_stderr_redirection(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / "sample.txt").write_text("sample", encoding="utf-8")

            # Check that built-in output and errors go to their respective files.
            result = self.run_shell(
                directory,
                "ls > listing.txt",
                "ls missing_folder 2> errors.txt",
            )

            listing = (directory / "listing.txt").read_text(encoding="utf-8")
            errors = (directory / "errors.txt").read_text(encoding="utf-8")

            self.assertIn("sample.txt", listing)
            self.assertIn("ls:", errors)
            self.assertEqual(result.stderr, "")

    def test_external_stdout_and_stderr_redirection(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)

            # rustc writes its version to stdout and invalid-option messages to stderr.
            self.run_shell(
                directory,
                "rustc --version > rustc-version.txt",
                "rustc --not-a-real-rustc-option 2> rustc-errors.txt",
            )

            version = (directory / "rustc-version.txt").read_text(encoding="utf-8")
            errors = (directory / "rustc-errors.txt").read_text(encoding="utf-8")

            self.assertIn("rustc", version)
            self.assertTrue(errors.strip())

    def test_tilde_expands_to_the_home_directory(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            result = self.run_shell(directory, "cd ~", "pwd")

            # Normalize paths so Windows separators and case don't affect comparison.
            actual = os.path.normcase(os.path.normpath(result.stdout.strip()))
            expected = os.path.normcase(os.path.normpath(str(Path.home())))

            self.assertEqual(actual, expected)

    def test_wildcard_and_dot_expansion(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / "match_one.txt").write_text("one", encoding="utf-8")
            (directory / "match_two.txt").write_text("two", encoding="utf-8")
            (directory / "other.md").write_text("other", encoding="utf-8")

            # Check wildcard matching and that . refers to the current directory.
            result = self.run_shell(directory, "ls match_*.txt", "ls .")
            output_lines = result.stdout.splitlines()

            self.assertIn("match_one.txt", output_lines)
            self.assertIn("match_two.txt", output_lines)
            self.assertIn("other.md", output_lines)


if __name__ == "__main__":
    unittest.main()