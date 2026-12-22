import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import maintenance
def kwargs_free(args):
    # Values travel as separate arguments, never through a shell.
    return all(isinstance(value,str) and ';' not in value and '$' not in value for value in args)
class Maintenance(unittest.TestCase):
    def test_prune_runs_after_capture_failure_and_receipt_does_not_hide_failure(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);root.chmod(0o700);calls=[]
            def execute(args,**kwargs):
                calls.append(args[-1])
                if len(calls)==1: raise subprocess.TimeoutExpired('private command',900)
                return subprocess.CompletedProcess(args,0)
            receipt=maintenance.run('ledger','/restricted/runtime.env',root,execute)
            self.assertEqual(calls,['ledger-capture','job-record','ledger-prune','job-record'])
            self.assertEqual(receipt['status'],'failed')
            self.assertEqual(json.loads((root/'ledger.json').read_text()),receipt)
            self.assertNotIn('private',json.dumps(receipt))

    def test_each_step_is_recorded_for_operators_and_a_failed_record_changes_nothing(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);root.chmod(0o700);calls=[]
            def execute(args,**kwargs):
                calls.append(args)
                if args[-1]=='job-record': raise OSError('database down')
                return subprocess.CompletedProcess(args,1 if args[-1]=='backup-prune' else 0)
            receipt=maintenance.run('backup','/restricted/runtime.env',root,execute)
            records=[dict(value.split('=',1) for value in args[args.index('--no-deps')+1:-1] if value!='-e') for args in calls if args[-1]=='job-record']
            self.assertEqual([(r['LIAR_JOB'],r['LIAR_JOB_STEP'],r['LIAR_JOB_OUTCOME'],r['LIAR_JOB_CODE']) for r in records],
                             [('backup','backup','succeeded','complete'),('backup','backup_prune','failed','failed')])
            for r in records: self.assertLessEqual(int(r['LIAR_JOB_STARTED']),int(r['LIAR_JOB_FINISHED']))
            # The job's own result and receipt do not depend on the record.
            self.assertEqual((receipt['status'],receipt['steps']),('failed',{'backup':'passed','backup-prune':'failed'}))
            self.assertEqual(receipt['recorded'],{'backup':False,'backup-prune':False})
            calls.clear()
            def recorded(args,**kwargs):
                calls.append(args);return subprocess.CompletedProcess(args,0)
            receipt=maintenance.run('ledger','/restricted/runtime.env',root,recorded)
            self.assertEqual((receipt['status'],receipt['recorded']),('passed',{'ledger-capture':True,'ledger-prune':True}))
            self.assertTrue(all(kwargs_free(args) for args in calls))

    def test_missing_and_stale_success_receipts_fail_status(self):
        with tempfile.TemporaryDirectory() as temp:
            self.assertEqual(maintenance.status(temp)['status'],'failed')
            for job in ['backup','ledger']:
                (Path(temp)/(job+'.json')).write_text(json.dumps({'job':job,'completed_at':'2000-01-01T00:00:00Z','status':'passed'}))
            self.assertEqual(maintenance.status(temp)['jobs'],{'backup':'failed','ledger':'failed'})
