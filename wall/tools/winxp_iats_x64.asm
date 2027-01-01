; Published IAT slots for the Windows XP compatibility shims (x64).
; Pairs with winxp_compat.c; placed ahead of kernel32/advapi32/ole32 import libraries.

EXTERN wall_FlsAlloc:PROC
EXTERN wall_FlsFree:PROC
EXTERN wall_FlsSetValue:PROC
EXTERN wall_FlsGetValue:PROC
EXTERN wall_SetThreadStackGuarantee:PROC
EXTERN wall_RegGetValueW:PROC
EXTERN wall_CoTaskMemAlloc:PROC
EXTERN wall_CoTaskMemFree:PROC
EXTERN wall_CoCreateFreeThreadedMarshaler:PROC
EXTERN wall_SHCreateDataObject:PROC

PUBLIC __imp_FlsAlloc
PUBLIC __imp_FlsFree
PUBLIC __imp_FlsSetValue
PUBLIC __imp_FlsGetValue
PUBLIC __imp_SetThreadStackGuarantee
PUBLIC __imp_RegGetValueW
PUBLIC __imp_CoTaskMemAlloc
PUBLIC __imp_CoTaskMemFree
PUBLIC __imp_CoCreateFreeThreadedMarshaler
PUBLIC __imp_SHCreateDataObject

.data
__imp_FlsAlloc                     DQ wall_FlsAlloc
__imp_FlsFree                      DQ wall_FlsFree
__imp_FlsSetValue                  DQ wall_FlsSetValue
__imp_FlsGetValue                  DQ wall_FlsGetValue
__imp_SetThreadStackGuarantee      DQ wall_SetThreadStackGuarantee
__imp_RegGetValueW                 DQ wall_RegGetValueW
__imp_CoTaskMemAlloc               DQ wall_CoTaskMemAlloc
__imp_CoTaskMemFree                DQ wall_CoTaskMemFree
__imp_CoCreateFreeThreadedMarshaler DQ wall_CoCreateFreeThreadedMarshaler
__imp_SHCreateDataObject           DQ wall_SHCreateDataObject
END
