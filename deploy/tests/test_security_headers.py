"""Security response headers of both nginx configurations (ADR0115)."""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
LOCALES = ["en", "ko", "ja", "zh-CN", "es", "pt-BR", "de", "fr"]
DENIED = ["accelerometer", "camera", "display-capture", "geolocation", "gyroscope", "hid", "magnetometer",
          "microphone", "midi", "payment", "serial", "usb", "xr-spatial-tracking"]


def render(**env):
    """Runs the generator the image build runs and returns the generated nginx maps."""
    with tempfile.TemporaryDirectory() as folder:
        output = Path(folder) / "routes.conf"
        clean = {key: value for key, value in os.environ.items()
                 if key not in {"VITE_PUBLIC_SITE_ORIGIN", "VITE_CMP_PROVIDER", "VITE_ADSENSE_CLIENT_ID", "LIAR_PUBLIC_CONFIG_FILE"}}
        subprocess.run(["node", "deploy/render-nginx.mjs", str(output)], cwd=ROOT, env={**clean, **env}, check=True,
                       capture_output=True, timeout=60)
        return output.read_text()


def block(config, variable):
    found = re.search(r"^map [^\n]* \$" + variable + r" \{\n(.*?)^\}", config, re.M | re.S)
    if not found:
        raise AssertionError("No map for $" + variable)
    return dict(re.findall(r'^\s+("?[^"\s]+"?|default)\s+"([^"]*)";$', found.group(1), re.M))


def policy(config):
    found = re.search(r'add_header Permissions-Policy "([^"]+)" always;', config)
    if not found:
        raise AssertionError("No Permissions-Policy header")
    return dict(part.strip().split("=", 1) for part in found.group(1).split(","))


class GameHeaders(unittest.TestCase):
    def test_hsts_is_sent_only_for_a_public_origin(self):
        self.assertEqual(block(render(), "strict_transport_security"), {"default": ""})
        published = render(VITE_PUBLIC_SITE_ORIGIN="https://sweeper.example.test")
        self.assertEqual(block(published, "strict_transport_security"), {"default": "max-age=31536000"})

    def test_documents_are_isolated_from_other_windows(self):
        self.assertEqual(block(render(), "cross_origin_opener_policy"), {"default": "same-origin"})

    def test_ad_documents_keep_their_popups(self):
        section = [{"heading": "Synthetic test heading", "body": "Automated test only."}]
        page = {"revision": "synthetic-test", "effectiveDate": "2026-11-14", "operator": "Synthetic operator",
                "contact": "test@example.test", "privacy": section, "terms": section}
        with tempfile.TemporaryDirectory() as folder:
            config = Path(folder) / "public-site.json"
            config.write_text(json.dumps({"policies": {locale: page for locale in LOCALES},
                                          "google": {kind: ["https://pagead2.googlesyndication.com"] for kind in ["frame", "image", "connect"]}}))
            rendered = render(VITE_PUBLIC_SITE_ORIGIN="https://sweeper.example.test", VITE_CMP_PROVIDER="google",
                              VITE_ADSENSE_CLIENT_ID="ca-pub-0000000000000001", LIAR_PUBLIC_CONFIG_FILE=str(config))
        opener = block(rendered, "cross_origin_opener_policy")
        ads = {f'"200:/{locale}{route}"' for locale in LOCALES for route in ["/", "/rules", "/consent"]}
        self.assertEqual(opener.pop("default"), "same-origin")
        self.assertEqual(set(opener), ads)
        self.assertEqual(set(opener.values()), {"same-origin-allow-popups"})

    def test_every_response_carries_the_headers_once(self):
        config = (ROOT / "deploy/nginx.conf").read_text()
        for line in ["add_header Strict-Transport-Security $strict_transport_security always;",
                     "add_header Cross-Origin-Opener-Policy $cross_origin_opener_policy always;"]:
            self.assertEqual(config.count(line), 1)
        self.assertEqual(config.count("add_header Permissions-Policy"), 1)
        # nginx drops the server's headers in a location that sets its own, so every directive is server-level.
        directives = re.findall(r"^[^#\n]*\badd_header\b", config, re.M)
        self.assertEqual(len(directives), len(re.findall(r"^        add_header ", config, re.M)))

    def test_game_blocks_device_features_but_leaves_clipboard_and_ads_alone(self):
        features = policy((ROOT / "deploy/nginx.conf").read_text())
        self.assertEqual(features, {name: "()" for name in DENIED})


class OperatorHeaders(unittest.TestCase):
    config = (ROOT / "deploy/admin/admin-nginx.conf").read_text()

    def test_console_is_https_only_and_isolated(self):
        for line in ['add_header Strict-Transport-Security "max-age=31536000" always;',
                     'add_header Cross-Origin-Opener-Policy "same-origin" always;']:
            self.assertEqual(self.config.count(line), 1)

    def test_console_keeps_passkeys_and_copying(self):
        features = policy(self.config)
        for name in DENIED:
            self.assertEqual(features.pop(name), "()")
        self.assertEqual(features, {"publickey-credentials-get": "(self)", "publickey-credentials-create": "(self)",
                                    "clipboard-write": "(self)"})

    def test_access_log_reason_is_current(self):
        self.assertNotIn("callback", self.config)


if __name__ == "__main__":
    unittest.main()
