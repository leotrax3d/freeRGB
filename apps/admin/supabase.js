import {createClient} from '@supabase/supabase-js';

// Both values are public. What an account may read is decided in the database:
// supabase/migrations, private.require_admin().
const url='https://npmusnanktruifnvznyv.supabase.co';
const key='sb_publishable_jMoyDUb-EFNWKhyR0xALFA_k0Vis944';

// The sign-in ends with the browser tab.
export const supabase=createClient(url,key,{auth:{storage:window.sessionStorage,detectSessionInUrl:false}});

export async function call(name,parameters={}) {
  const {data,error}=await supabase.rpc(name,parameters);
  if(error)throw new Error(['42501','PT403'].includes(error.code)?'Dieses Konto hat keinen Zugriff.':error.message||'Anfrage fehlgeschlagen.');
  return data;
}
