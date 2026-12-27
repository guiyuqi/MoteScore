import os
from pathlib import Path
import tempfile
import unittest

import marker_study as study


class MarkerControls(unittest.TestCase):
    def test_common_boundaries(self):
        for mode in study.MODES:
            marks = [0, 2] if mode != 'full' else [0, 1, 2]
            lines = [f'control {i+1} {i+2} {i} 0' for i in range(3)]
            for i in marks:
                lines.extend([f'a|{i} write {i+1}', f'a|{i} complete {i+2} 1'])
            data = '\n'.join(lines)
            r = study.analyze(data, 'a', 3, mode, [0, 1, 2])
            self.assertEqual(r['measuredTicks'], 1)
            self.assertEqual(r['commands'], 3)
            for bad in [data.replace('control 2', 'control 1'), data.replace('control 2 3 1 0','control 2 3 1 1'),
                        data.replace('a|0', 'b|0'), data + '\na|2 write 4', data.replace('3 4 2 0', '3 4 1 0')]:
                with self.subTest(mode=mode, bad=bad), self.assertRaises(ValueError):
                    study.analyze(bad, 'a', 3, mode, [0, 1, 2])

    def test_control_copy_restored_on_interrupt(self):
        original = study.lab.CONTROLS
        previous = os.environ.get('MCFX_MARKER_CONTROL')
        with tempfile.TemporaryDirectory() as tmp, self.assertRaises(InterruptedError):
            with study.controls(Path(tmp)):
                fn = study.lab.CONTROLS / "data/mcfx_lab/function"
                self.assertNotEqual(original, study.lab.CONTROLS)
                self.assertEqual((fn/'silent.mcfunction').read_text().count('$(nonce)|",extra'), 2)
                self.assertEqual((fn/'full.mcfunction').read_text().count('$(nonce)|",extra'), 3)
                self.assertIn('1..$(inner) run title MCFXObserver actionbar {text:"."}', (fn/'light.mcfunction').read_text())
                raise InterruptedError()
        self.assertEqual(study.lab.CONTROLS, original)
        self.assertEqual(os.environ.get('MCFX_MARKER_CONTROL'), previous)

    def test_change_one_jvm_factor(self):
        p = study.lab.JVM_PRESETS
        self.assertEqual(p['gen-pretouch'], p['gen-fixed'] + ('-XX:+AlwaysPreTouch',))
        for name, xms in [('gen-fixed',3072), ('gen-warm',1536)]:
            self.assertEqual(p[name], (f'-Xms{xms}M', *p['generational'][1:]))
