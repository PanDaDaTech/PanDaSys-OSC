; Published IAT slots for the Windows XP compatibility shims (x86 / stdcall).
; Pairs with winxp_compat.c; placed ahead of kernel32/advapi32/ole32 import libraries.

.386
.model flat, stdcall

EXTERN _wall_FlsAlloc@4:PROC
EXTERN _wall_FlsFree@4:PROC
EXTERN _wall_FlsSetValue@8:PROC
EXTERN _wall_FlsGetValue@4:PROC
EXTERN _wall_SetThreadStackGuarantee@4:PROC
EXTERN _wall_RegGetValueW@28:PROC
EXTERN _wall_CoTaskMemAlloc@4:PROC
EXTERN _wall_CoTaskMemFree@4:PROC
EXTERN _wall_CoCreateFreeThreadedMarshaler@8:PROC
EXTERN _wall_SHCreateDataObject@24:PROC

PUBLIC __imp__FlsAlloc@4
PUBLIC __imp__FlsFree@4
PUBLIC __imp__FlsSetValue@8
PUBLIC __imp__FlsGetValue@4
PUBLIC __imp__SetThreadStackGuarantee@4
PUBLIC __imp__RegGetValueW@28
PUBLIC __imp__CoTaskMemAlloc@4
PUBLIC __imp__CoTaskMemFree@4
PUBLIC __imp__CoCreateFreeThreadedMarshaler@8
PUBLIC __imp__SHCreateDataObject@24

.data
__imp__FlsAlloc@4                      DD OFFSET _wall_FlsAlloc@4
__imp__FlsFree@4                       DD OFFSET _wall_FlsFree@4
__imp__FlsSetValue@8                   DD OFFSET _wall_FlsSetValue@8
__imp__FlsGetValue@4                   DD OFFSET _wall_FlsGetValue@4
__imp__SetThreadStackGuarantee@4       DD OFFSET _wall_SetThreadStackGuarantee@4
__imp__RegGetValueW@28                 DD OFFSET _wall_RegGetValueW@28
__imp__CoTaskMemAlloc@4                DD OFFSET _wall_CoTaskMemAlloc@4
__imp__CoTaskMemFree@4                 DD OFFSET _wall_CoTaskMemFree@4
__imp__CoCreateFreeThreadedMarshaler@8 DD OFFSET _wall_CoCreateFreeThreadedMarshaler@8
__imp__SHCreateDataObject@24           DD OFFSET _wall_SHCreateDataObject@24
END
