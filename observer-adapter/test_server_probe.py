import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import clocktrace
import server_probe


class ServerProbe(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / 'mcfx-clock.tsv'
        self.log = self.path.with_name('mcfx-gc.log')
        self.log.write_text('[10000000ns] GC(2) Pause Young 4.100ms\n'
                            '[10000001ns] Safepoint "G1" Total: 5100000 ns\n'
                            '[400000000ns] Safepoint "Unrelated" Total: 50000000 ns\n')
        self.content = ('clock 2\nanchor 900500000 0 900500000 0\n'
                        'x|0 write 900500000 900500001 1 1 900500001 900500002\n'
                        'x|0 complete 900500003 1\nx|0 end 900500004 0\n'
                        'loop 900500010 900500011\nbeat 900500010 971000000\n'
                        'x|1 write 1060500000 1060500001 1 1 1060500001 1060500002\n'
                        'x|1 end 1060500003 0\nx|1 complete 1061500002 1\n')
        self.path.write_text(self.content)
        self.data = dict(plan=dict(mode='live'), frames=[],
                         fences=[dict(tick=i, queueMs=0, networkMs=i*160, elapsedMs=i*160) for i in range(2)])

    def join(self):
        return clocktrace.join(self.path,dict(id='x'),self.data['fences'],self.data)

    def test_anchors_and_completion_timeline_with_independent_client_clock(self):
        self.assertTrue(self.join())
        data = self.data
        self.assertEqual(data["serverProbe"]["offsetNs"],900000000)
        self.assertEqual(len(data["serverProbe"]["safepoints"]),1)
        self.assertEqual(data["serverProbe"]["gc"][0]["id"],2)
        result = clocktrace.analyze(data, 2)
        probe = result["serverProbe"]
        self.assertEqual((probe["maxWriteMs"],probe["maxHeartbeatMs"],probe["maxGcMs"]),(1,70.5,4.1))
        gap, = result['stalls']
        self.assertEqual((gap['stage'],gap['serverPauseMs'],gap['completionGapMs']),("服务端推进",5.1,161))
        self.assertEqual(len(gap['evidence']),2)

    def test_does_not_claim_pauses_outside_completion_window(self):
        self.join()
        self.data['fences'][0]['completeMs'] = 20
        gap, = clocktrace.analyze(self.data, 2)['stalls']
        self.assertEqual(gap['serverPauseMs'],0)

    @patch('clocktrace.time.sleep')
    def test_refuse_missing_failed_duplicated_reversed_or_dropped_markers(self, _):
        for s in ['', 'x|0 complete 900500003 0\n','x|0 complete 900500001 1\n',
                  'x|0 complete 900500003 1\nx|0 complete 900500003 1\n']:
            self.path.write_text(self.content.replace('x|0 complete 900500003 1\n',s))
            with self.assertRaises(ValueError):
                self.join()
        self.path.write_text(self.content.replace('900500000 0\n','900500000 1\n'))
        with self.assertRaises(ValueError):
            self.join()

    @patch('clocktrace.time.sleep')
    def test_previous_jvm_log_is_ignored_for_uninstrumented_runs(self, _):
        self.path.write_text(self.content.replace('x|', 'old|'))
        self.assertFalse(self.join())
        self.assertNotIn('serverProbe', self.data)

    def test_missing_log_is_not_zero_gc(self):
        self.log.unlink()
        with self.assertRaises(ValueError):
            self.join()

    def test_old_raw_keeps_original_schema(self):
        self.assertNotIn('serverProbe',clocktrace.analyze(self.data,2))
