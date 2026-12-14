export const cdpModule = `
  const stream = () => {
    const handlers = new Set();
    return {
      on(handler) { handlers.add(handler); return () => handlers.delete(handler); },
      emit(value) { for (const handler of [...handlers]) handler(value); },
      size() { return handlers.size; },
    };
  };
  export const event = stream();
  const closed = stream();
  export const detached = { ...closed, emit(value) { sessions.delete(value.session); closed.emit(value); } };
  export const calls = [];
  export const sessions = new Map();
  let next = 0;
  let held = null;
  let failure = null;
  let exception = false;
  export const throwInPage = () => { exception = true; };
  export const fail = (method) => { failure = method; };
  export const hold = (method) => {
    let release;
    const promise = new Promise(resolve => { release = resolve; });
    held = { method, promise };
    return release;
  };
  export const attach = async (tabId) => {
    if (typeof tabId !== 'string') throw new Error('attach requires a string tabId');
    const session = ++next;
    sessions.set(session, tabId);
    calls.push({ method: 'attach', tabId, session });
    return { session, targetId: 'target-' + session };
  };
  export const send = async (session, method, params) => {
    if (typeof session !== 'number' || typeof method !== 'string') throw new Error('send requires positional arguments');
    calls.push({ session, method, params });
    if (held?.method === method) { const pending = held.promise; held = null; await pending; }
    if (failure === method) { failure = null; throw new Error('host refused ' + method); }
    if (method === 'Runtime.enable') event.emit({ session, method: 'Runtime.executionContextCreated', params: { context: { id: session + 2000, auxData: { isDefault: true, frameId: 'frame-' + session } } } });
    if (method === 'Page.getFrameTree') return { result: { frameTree: { frame: { id: 'frame-' + session } } } };
    if (method === 'Page.createIsolatedWorld') return { result: { executionContextId: session + 1000 } };
    if (method === 'Runtime.evaluate' && exception) { exception = false; return { result: { exceptionDetails: { text: 'picker failed' } } }; }
    return { result: { result: { type: 'undefined' } } };
  };
  export const detach = async (session) => {
    calls.push({ method: 'detach', session });
    return sessions.delete(session);
  };
  export const binding = (session, payload) => event.emit({
    session, method: 'Runtime.bindingCalled',
    params: { name: 'ardiaBoostZap', executionContextId: session + 1000, payload: typeof payload === 'string' ? payload : JSON.stringify(payload) },
  });
`;
