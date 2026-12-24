"""Role-aware prompt editing and mapping to three public message APIs."""
import re
ROLES=('system','user','assistant')

def validate(rows):
    if not isinstance(rows,list) or len(rows)>32:raise ValueError('提示消息最多 32 条')
    for row in rows:
        if (not isinstance(row,dict) or set(row)!={'role','content'} or row['role'] not in ROLES
                or type(row['content']) is not str or len(row['content'])>16384 or not row['content'].strip()):
            raise ValueError('每条提示消息需要有效角色和内容')
    return rows

def apply(kind,data,rows,variables,image=None):
    if not rows:return
    # Single-pass substitution leaves braces inside the input text untouched.
    pattern=re.compile(r'\{('+'|'.join(variables)+r')\}')
    messages=[{'role':m['role'],'content':pattern.sub(lambda v:variables[v[1]],m['content'])} for m in rows]
    if not any(m['role']=='user' for m in messages):messages.append({'role':'user','content':variables.get('text','')})
    user=max(i for i,m in enumerate(messages) if m['role']=='user')
    if kind=='openai':
        if image:
            txt=messages[user]['content']
            messages[user]['content']=[{'type':'text','text':txt},{'type':'image_url','image_url':{'url':'data:image/png;base64,'+image}}]
        data['messages']=messages
        return
    system='\n\n'.join(m['content'] for m in messages if m['role']=='system')
    if kind=='anthropic':
        if image:
            txt=messages[user]['content']
            messages[user]['content']=[{'type':'text','text':txt},{'type':'image','source':{'type':'base64','media_type':'image/png','data':image}}]
        data['system']=system
        data['messages']=[m for m in messages if m['role']!='system']
    elif kind=='gemini':
        data['systemInstruction']={'parts':[{'text':system}]}
        data['contents']=[]
        for i,m in enumerate(messages):
            if m['role']=='system':continue
            parts=[{'text':m['content']}]
            if image and i==user:parts.append({'inlineData':{'mimeType':'image/png','data':image}})
            data['contents'].append({'role':'model' if m['role']=='assistant' else 'user','parts':parts})

def __getattr__(name):
    if name in ('PromptEditor',):
        import legacy_provider_prompts
        return getattr(legacy_provider_prompts, name)
    raise AttributeError(name)
