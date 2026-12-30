#!/usr/bin/env python3
import json, os, sys
home = os.path.dirname(os.path.abspath(__file__))
tool = os.path.basename(sys.argv[0])
args = sys.argv[1:]
mode_file = os.path.join(home, 'mode')
mode = open(mode_file).read() if os.path.exists(mode_file) else ''
with open(os.path.join(home, 'log'), 'a') as log:
    log.write(json.dumps([tool] + args) + '\n')

def out(value):
    print(json.dumps(value), flush=True)

out_in = mode != 'signed-out'
if args[:2] == ['auth', 'status']:
    out({'loggedIn': out_in}); sys.exit(0)
if args[:2] == ['login', 'status']:
    print('Not logged in', file=sys.stderr) if not out_in else print('ok'); sys.exit(0 if out_in else 1)
if args == ['whoami']:
    print('me' if out_in else 'Not logged in'); sys.exit(0)
if args in (['login'], ['auth', 'login']):
    if mode == 'hang':
        import time; time.sleep(30)
    sys.exit(0)
if mode == 'crash':
    print('boom', file=sys.stderr); sys.exit(1)
if mode == 'hang':
    import time; time.sleep(30)
if mode == 'silent':
    sys.exit(0)
if args == ['debug', 'models']:
    out({'models': [{'slug': 'gpt-x', 'display_name': 'GPT X', 'visibility': 'list', 'input_modalities': ['text', 'image'], 'context_window': 100000}, {'slug': 'hidden', 'visibility': 'hide'}]}); sys.exit(0)
model = args[args.index('--model') + 1] if '--model' in args else ''
if tool == 'codex':
    prompt = sys.stdin.read()
    if model == 'fail':
        out({'type': 'turn.failed', 'error': {'message': 'nope'}}); sys.exit(1)
    if model == 'error':
        out({'type': 'error', 'message': 'lost'}); sys.exit(1)
    if model == 'early':
        sys.exit(1)
    out({'type': 'thread.started'})
    out({'type': 'item.completed', 'item': {'type': 'agent_message', 'text': 'Hello'}})
    out({'type': 'item.completed', 'item': {'type': 'agent_message', 'text': 'again'}})
    out({'type': 'turn.completed'}); sys.exit(0)
if tool == 'claude':
    first = json.loads(sys.stdin.readline())
    out({'type': 'system'})
    if first['type'] == 'control_request':
        models = [] if mode == 'empty' else [{'value': 'opus', 'displayName': 'Opus'}, {'value': ''}]
        out({'type': 'control_response', 'response': {'response': {'models': models}}}); sys.exit(0)
    if model == 'fail':
        out({'type': 'result', 'is_error': True, 'errors': ['bad']}); sys.exit(1)
    if model == 'early':
        sys.exit(1)
    print('noise', flush=True)
    out({'type': 'stream_event', 'event': {'delta': {'type': 'thinking_delta'}}})
    if model != 'whole':
        out({'type': 'stream_event', 'event': {'delta': {'type': 'text_delta', 'text': 'Hi'}}})
    out({'type': 'result', 'is_error': False, 'result': 'Whole'}); sys.exit(0)
for line in sys.stdin:
    msg = json.loads(line)
    method = msg.get('method')
    if method is None:
        continue
    def reply(result):
        out({'jsonrpc': '2.0', 'id': msg['id'], 'result': result})
    if method == 'initialize':
        print('starting', flush=True)
        out({'jsonrpc': '2.0', 'method': 'note', 'params': {}})
        out({'jsonrpc': '2.0', 'id': 999, 'result': {}})
        methods = [{'id': 'cached_token'}] if out_in else [{'id': 'grok.com'}]
        reply({'authMethods': methods, 'agentCapabilities': {'promptCapabilities': {'image': True}},
               '_meta': {'defaultAuthMethodId': 'cached_token', 'modelState': {'availableModels': [{'modelId': 'grok-1', 'name': 'Grok 1'}]}}})
    elif method == 'authenticate':
        reply({})
    elif method == 'session/new':
        if model == 'fail':
            out({'jsonrpc': '2.0', 'id': msg['id'], 'error': {'code': -1, 'message': 'refused'}}); continue
        reply({'sessionId': 's1'})
    elif method == 'session/prompt':
        out({'jsonrpc': '2.0', 'id': 'p', 'method': 'session/request_permission', 'params': {}})
        out({'jsonrpc': '2.0', 'id': 'q', 'method': 'other', 'params': {}})
        out({'jsonrpc': '2.0', 'method': 'session/update', 'params': {'update': {'sessionUpdate': 'agent_thought_chunk'}}})
        out({'jsonrpc': '2.0', 'method': 'session/update', 'params': {'update': {'sessionUpdate': 'agent_message_chunk', 'content': {'type': 'text', 'text': 'Hey'}}}})
        reply({'stopReason': 'refusal' if model == 'refuse' else 'end_turn'})
