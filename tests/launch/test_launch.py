"""Exercise launch plans without starting a public service or using operator files."""
import importlib.util
from argparse import Namespace
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]


def load(name, directory):
    spec = importlib.util.spec_from_file_location(name, ROOT / directory / "launch.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class LaunchTests(unittest.TestCase):
    def test_entrypoints_from_another_directory(self):
        for directory in ("tests/launch", "deploy/launch"):
            for ext in ("command", "sh", "cmd"):
                path = ROOT / directory / f"start.{ext}"
                self.assertTrue(path.is_file(), path)
                if (sys.platform == "win32") != (ext == "cmd"):
                    continue
                result = subprocess.run([str(path), "--help"], cwd=ROOT.parent,
                                        capture_output=True, check=True)
                self.assertIn(b"game", result.stdout)
                self.assertIn(b"admin", result.stdout)

    def test_test_db_and_lan_are_isolated(self):
        test = load("playtest", "tests/launch")
        game = test.database("game")
        admin = test.database("admin")
        self.assertNotEqual(game, admin)
        self.assertIn("127.0.0.1:54330", game)
        self.assertIn("127.0.0.1:54329", admin)
        self.assertEqual(test.bind_address("127.0.0.1"), "127.0.0.1")
        self.assertEqual(test.bind_address("192.168.1.50"), "192.168.1.50")
        for bad in ("0.0.0.0", "8.8.8.8", "::", "169.254.1.1", "example.org"):
            with self.assertRaises(ValueError):
                test.bind_address(bad)

    def test_deployment_selects_one_stack_and_stops_in_order(self):
        deploy = load("deployment", "deploy/launch")
        with tempfile.TemporaryDirectory() as folder:
            config = Path(folder)
            for file in ("runtime.env", "providers.yml", "admin.env"):
                (config / file).touch()
            with patch.object(deploy, "run") as run:
                deploy.execute(config, "game", "start")
                self.assertEqual(run.call_count, 2)
                self.assertNotIn("tunnel", run.call_args.args[0])
                self.assertNotIn(str(config / "providers.yml"), run.call_args.args[0])
                run.reset_mock()
                deploy.execute(config, "public", "start")
                self.assertIn("tunnel", run.call_args.args[0])
                self.assertIn(str(config / "providers.yml"), run.call_args.args[0])
                run.reset_mock()
                deploy.execute(config, "admin", "stop")
                self.assertIn("tailnet", run.call_args.args[0])
                self.assertNotIn("server", run.call_args.args[0])
                run.reset_mock()
                deploy.execute(config, "public", "stop")
                self.assertEqual(run.call_args.args[0][-2:], ["stop", "server"])
                run.reset_mock()
                run.return_value = b"running-server"
                with self.assertRaises(ValueError):
                    deploy.execute(config, "public", "finish")
                self.assertEqual(run.call_count, 1)
                run.return_value = b""
                deploy.execute(config, "public", "finish")
                self.assertEqual(run.call_args.args[0][-1], "stop")
                self.assertNotIn("down", run.call_args.args[0])

    def test_missing_production_files_never_fall_back_to_test_configuration(self):
        deploy = load("deployment", "deploy/launch")
        with tempfile.TemporaryDirectory() as folder, patch.object(deploy, "run") as run:
            config = Path(folder)
            (config / "runtime.env").touch()
            with self.assertRaises(ValueError):
                deploy.execute(config, "public", "start")
            run.assert_not_called()
            with self.assertRaises(ValueError):
                deploy.execute(config, "game", "bootstrap")
            run.assert_not_called()

    def test_lan_needs_a_separate_certificate_and_an_explicit_hostname(self):
        test = load("playtest", "tests/launch")
        args = Namespace(host="192.168.1.50", port=8445, name="game.local",
                         cert=None, key=None)
        with self.assertRaises(ValueError):
            test.game_settings(args)
        args.host, args.name = "127.0.0.1", None
        self.assertEqual(test.game_settings(args)["LIAR_PLAYTEST_ORIGIN"],
                         "https://localhost:8445")
        args.port = 8444
        with self.assertRaises(ValueError):
            test.game_settings(args)


if __name__ == "__main__":
    unittest.main()
