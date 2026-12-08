#!/usr/bin/env python3
"""Read-only WASM module import/export inspection. Does not replace a code audit.

Parses core WebAssembly section framing and the import/export tables rather than
searching arbitrary binary substrings. Rejects suspicious upgrade surfaces and
missing ABI exports; compiled bytes are separately SHA-256 bound to provenance.
"""
import argparse
from pathlib import Path
import sys

MAGIC = b"\x00asm\x01\x00\x00\x00"
REQUIRED = {"initialize", "create_allocation", "request_payment", "approve_payment", "execute_payment", "reclaim_expired"}
FORBIDDEN = ("upgrade", "migrat", "update_current_contract_wasm", "authorize_as_current_contract")
class InvalidWasm(ValueError):
    pass

def number(blob, pos):
    value=0
    for i in range(5):
        if pos>=len(blob):raise InvalidWasm("truncated unsigned LEB128")
        octet=blob[pos];pos+=1
        value |= (octet&127)<<(i*7)
        if octet&128==0:
            if value>0xffffffff:raise InvalidWasm("LEB128 exceeds u32")
            return value,pos
    raise InvalidWasm("oversized u32 LEB128")

def name(blob,pos):
    n,pos=number(blob,pos)
    if n>2048 or pos+n>len(blob):raise InvalidWasm("truncated or oversized WASM name")
    try:s=blob[pos:pos+n].decode("utf-8")
    except UnicodeDecodeError as e:raise InvalidWasm("invalid UTF-8 import/export") from e
    return s,pos+n

def limits(blob,pos):
    flags,pos=number(blob,pos)
    if flags & ~0x7:raise InvalidWasm("unsupported table/memory limits flags")
    _,pos=number(blob,pos)
    if flags&1:_,pos=number(blob,pos)
    return pos

def imports(blob):
    pos=0
    count,pos=number(blob,pos)
    if count>10000:raise InvalidWasm("excessive imports")
    names=[]
    for _ in range(count):
        module,pos=name(blob,pos);field,pos=name(blob,pos)
        if pos>=len(blob):raise InvalidWasm("truncated import kind")
        kind=blob[pos];pos+=1
        names.append(module+"."+field)
        if kind==0:_,pos=number(blob,pos)
        elif kind==1:
            if pos>=len(blob):raise InvalidWasm("missing table type")
            pos=limits(blob,pos+1)
        elif kind==2:pos=limits(blob,pos)
        elif kind==3:
            if pos+2>len(blob):raise InvalidWasm("truncated global type")
            pos+=2
        elif kind==4:
            if pos>=len(blob):raise InvalidWasm("truncated tag")
            _,pos=number(blob,pos+1)
        else:raise InvalidWasm("invalid import kind")
    if pos!=len(blob):raise InvalidWasm("invalid import section trailing bytes")
    return names

def exports(blob):
    pos=0
    count,pos=number(blob,pos)
    if count>10000:raise InvalidWasm("excessive exports")
    names=[]
    for _ in range(count):
        field,pos=name(blob,pos)
        if pos>=len(blob):raise InvalidWasm("truncated export kind")
        kind=blob[pos];pos+=1
        if kind>4:raise InvalidWasm("invalid export kind")
        _,pos=number(blob,pos)
        names.append(field)
    if pos!=len(blob):raise InvalidWasm("invalid export section trailing bytes")
    return names

def inspect(data,require_abi=True):
    if not data.startswith(MAGIC):raise InvalidWasm("not a core WebAssembly 1 module")
    if len(data)<16:raise InvalidWasm("incomplete WASM module")
    pos=len(MAGIC)
    import_names=[];export_names=[]
    seen=set()
    while pos<len(data):
        section=data[pos];pos+=1
        length,pos=number(data,pos)
        if length>len(data)-pos:raise InvalidWasm("section length exceeds module")
        content=data[pos:pos+length];pos+=length
        if section!=0 and section in seen:raise InvalidWasm("duplicate non-custom WASM section")
        seen.add(section)
        if section==2:import_names=imports(content)
        elif section==7:export_names=exports(content)
        elif section>13:raise InvalidWasm("unsupported WASM section identifier")
    if any(any(deny in name.lower() for deny in FORBIDDEN) for name in import_names+export_names):
        raise InvalidWasm("upgrade/migration authorization surface detected")
    if require_abi and not REQUIRED.issubset(export_names):
        raise InvalidWasm("required vault exports missing: "+",".join(sorted(REQUIRED-set(export_names))))
    if require_abi and not import_names:
        raise InvalidWasm("Soroban host imports are missing")
    return {"import_count":len(import_names),"export_count":len(export_names),"exports":export_names}

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--wasm",required=True)
    args=p.parse_args()
    details=inspect(Path(args.wasm).read_bytes())
    print("PASS WASM structure and immutable vault ABI inspection: "+str(details))

if __name__=="__main__":
    try:main()
    except (InvalidWasm,OSError) as e:
        print("WASM INSPECTION FAILED:",e,file=sys.stderr)
        sys.exit(1)
