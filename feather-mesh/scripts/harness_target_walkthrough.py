#!/usr/bin/env python3
"""Deterministic local terminal acceptance for the harness target. No inference.
Uses real registered bytes, core mutations, and PTY confirmations. This is not
hosted browser/model evidence. Never use this driver against a live workspace.
"""
import argparse, json, os, subprocess, sys, tempfile, time
from pathlib import Path
from tui_walkthrough import ScreenSession, event
from test_tui_pty import CLI, WORKSPACE

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--output',type=Path,required=True);args=parser.parse_args()
    if args.output.exists(): raise SystemExit('Choose a fresh evidence output')
    report={'environment':'local_pty','platform':sys.platform,'transport':'deterministic_replay','hosted_browser':False,'model_requests':0,'cost_usd':0,'workflows':[],'passed':False}
    sessions=[];start=time.monotonic()
    try:
      with tempfile.TemporaryDirectory(prefix='feam-harness-target-') as temp:
        root=Path(temp);demo=root/'demo';state=root/'state'
        subprocess.run([str(WORKSPACE/'scripts/tui_agent_stage1_demo.sh'),str(demo)],check=True,stdout=subprocess.DEVNULL,env=dict(os.environ,FEAM_EXECUTABLE=str(CLI)))
        def launch(project,turns,name):
            replay=root/(name+'.json');replay.write_text(json.dumps(turns))
            s=ScreenSession([str(CLI),'--project',str(project),'tui','--agent','fake'],state,{'FEAM_TUI_REPLAY':str(replay)});sessions.append(s);s.until('versions;');return s
        def ask(s,prompt): s.send('a'+prompt+'\r')
        def tool(name,args,identity): return [event(name,args,identity)]
        def answer(text='Ready for the next step.'):return [{'TextDelta':text}]
        def record(name,t,checks,interventions):report['workflows'].append({'workflow':name,'passed':True,'end_to_end_seconds':time.monotonic()-t,'checks':checks,'human_interventions':0,'scripted_local_input_actions':interventions,'model_requests':0,'cost_usd':0})
        consumer=demo/'client with spaces';provider=demo/'provider'
        extra=json.loads(provider.joinpath('temperature-v1.json').read_text());extra['version']='v2';extra['limitations']='different declared scientific interval';extra_path=provider/'temperature-v2.json';extra_path.write_text(json.dumps(extra))
        subprocess.run([str(CLI),'--project',str(provider),'serve',str(provider/'serving'),'--metadata',str(extra_path)],check=True,stdout=subprocess.DEVNULL)
        table='product://climate/observations';raster='product://climate/temperature'
        turns=[tool('catalog.search',{'text':'observations'},'search'),answer('Choose Daily observations v1 or v2.'),
               tool('session.select',{'selections':[{'reference':table,'version':'v1'},{'reference':table,'version':'v2'}]},'select-pair'),tool('product.compare',{},'compare'),answer('Manifest evidence compared. Units and limitations remain declarations.'),
               tool('session.select',{'selections':[{'reference':table,'version':'v2'}]},'select-second'),tool('data.inspect',{'inspection':{'operation':'table','columns':['station_id','temperature'],'limit':2}},'read-table'),
               tool('workflow.stage',{},'stage-deny'),tool('workflow.stage',{},'stage-confirm'),
               tool('operation.status',{},'receipt'),answer('The authoritative local receipt records the copy.'),
               tool('catalog.search',{'text':'temperature'},'raster-search'),tool('session.select',{'selections':[{'reference':raster,'version':'v1'},{'reference':raster,'version':'v2'}]},'raster-pair'),tool('product.compare',{},'raster-compare'),tool('session.select',{'selections':[{'reference':raster,'version':'v1'}]},'raster-select'),tool('data.inspect',{'inspection':{'operation':'raster','asset':'raster','band':1,'x':0,'y':0,'width':2,'height':1}},'read-raster')]
        # Fixture asset IDs are authoritative; do not infer one from its filename.
        manifest=json.loads(provider.joinpath('serving/manifest.json').read_text())
        raster_asset=next(v['assets'][0]['id'] for p in manifest['products'] if p['id']=='temperature' for v in p['versions'])
        turns[-1][0]['ToolCall']['arguments']['inspection']['asset']=raster_asset
        turns.append(tool('workflow.stage',{},'raster-stage'))
        s=launch(consumer,turns,'consumer');t=time.monotonic()
        ask(s,'Find observations suitable for my scientific question.');s.until('Assistant response received.')
        ask(s,'Compare those two exact versions.');s.until('Assistant response received.')
        ask(s,'Use the second dataset and inspect two rows.');s.review();s.send('y');s.until('Local evidence retained.')
        destination=root/'selected copy';ask(s,'Stage the observations I selected.');s.until('Local selection');s.send(str(destination)+'\r');s.review();s.send('n');assert not destination.exists()
        ask(s,'Stage that same dataset.');s.review();s.send('y');s.until('Operation committed:')
        receipt=json.loads(destination.with_name(destination.name+'.feam-receipt.json').read_text());assert receipt['version']=='v2';assert len(receipt['delivered'])==2
        ask(s,'Which version was copied?');s.until('Assistant response received.')
        record('consumer_table',t,['discovery','comparison','ordinary second reference','bounded query','denial','selected-version staging','receipt follow-up'],4)
        t=time.monotonic();ask(s,'Inspect the temperature raster window.');s.review();s.send('y');s.until('Local evidence retained.');s.send('\t');s.command('export raster-evidence.json');s.review();s.send('y');s.until('Saved')
        evidence=json.loads(consumer.joinpath('.feam/exports/raster-evidence.json').read_text());assert evidence['result']['pixels']==[[7,8]]
        raster_copy=root/'raster-copy.tif';ask(s,'Stage this raster version.');s.until('Local selection');s.send(str(raster_copy)+'\r');s.review();s.send('y');s.until('Operation committed:')
        import rasterio
        with rasterio.open(raster_copy) as image: assert image.read(1).tolist()==[[7,8],[9,10]]
        for reference,version,expected in [(table,'v2','assert result.height == 4'),(raster,'v1','assert result.tolist() == [[7,8],[9,10]]')]:
            generated=json.loads(subprocess.check_output([str(WORKSPACE/'target/debug/examples/scientific_example'),str(consumer),reference,version]))
            assert generated['status']=='generated_not_executed'
            subprocess.run([sys.executable,'-c',generated['code']+'\n'+expected],check=True,env=dict(os.environ,FEAM_EXECUTABLE=str(CLI)),capture_output=True,cwd=root)
        record('consumer_raster',t,['comparison','registered window','known pixels','local evidence export','verified stage','native execution of generated Polars and Rasterio examples'],4);s.send('q');s.finish()
        for kind,product in [('table','observations'),('raster','temperature')]:
            reference='product://climate/'+product
            draft=json.loads(provider.joinpath(product+'-v1.json').read_text());draft['version']='harness-update';draft['description']='Updated scientific observations';draft['contact']='';draft['owner_team']='WrongTeam';draft_path=provider/(kind+' update draft.json');draft_path.write_text(json.dumps(draft))
            turns=[tool('catalog.search',{'text':product},'p-search'),tool('session.select',{'selections':[{'reference':reference,'version':'v1'}]},'p-prior'),tool('publication.start',{'kind':kind},'p-start'),
                   tool('publication.validate',{'patch':{'owner_team':'Climate'}},'p-correct'),tool('publication.review',{},'p-review'),
                   tool('product.inspect',{'reference':reference,'version':'harness-update'},'p-verify'),answer('The committed update is registered.'),
                   tool('workflow.withdraw',{},'p-withdraw'),tool('catalog.search',{'text':product},'p-final'),answer('The withdrawn version is no longer discoverable.')]
            s=launch(provider,turns,'producer-'+kind);t=time.monotonic();ask(s,'Prepare an update from my previous '+product+' version.');s.until('Local selection');s.send(str(draft_path)+'\r');s.review();s.send('y');s.until('Contact (local only)');s.send('producer@example.test\r');s.review();s.send('y');s.until('WrongTeam')
            ask(s,'Correct the owner team to Climate, which I confirm.');s.until('Assistant response received.')
            ask(s,'Validate and review this corrected draft.');s.review();s.send('y');s.until('validated metadata');s.send('y');s.until('Operation committed:')
            manifest=json.loads(provider.joinpath('serving/manifest.json').read_text());assert any(v['version']=='harness-update' for p in manifest['products'] if p['id']==product for v in p['versions'])
            ask(s,'Verify the update is discoverable.');s.until('Assistant response received.')
            ask(s,'Withdraw that version.');s.until('Local selection');s.send('superseded by corrected evidence\r');s.review();s.send('y');s.until('Operation committed:')
            ask(s,'Check discovery after withdrawal.');s.until('Assistant response received.')
            manifest=json.loads(provider.joinpath('serving/manifest.json').read_text());assert next(v for p in manifest['products'] if p['id']==product for v in p['versions'] if v['version']=='harness-update')['lifecycle']=='withdrawn'
            record('producer_'+kind,t,['selected baseline','local draft picker','missing private fact','validation error correction','manifest diff review','publish','discover','withdraw','catalog follow-up'],8)
            s.send('q');s.finish()
        report['passed']=True

    except Exception as error:
        report['failure']=str(error);raise
    finally:
        for s in sessions:s.close()
        report['elapsed_seconds']=time.monotonic()-start;args.output.write_text(json.dumps(report,indent=2))
    print(json.dumps(report,indent=2))
if __name__=='__main__': main()
