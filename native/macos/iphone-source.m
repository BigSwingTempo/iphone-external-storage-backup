#import <Foundation/Foundation.h>
#import <AppKit/AppKit.h>
#import <ImageCaptureCore/ImageCaptureCore.h>
#import <stdio.h>
#import <stdlib.h>

static void emit(NSDictionary *value) {
    NSData *data=[NSJSONSerialization dataWithJSONObject:value options:0 error:nil];
    if(data){fwrite(data.bytes,1,data.length,stdout);fputc('\n',stdout);fflush(stdout);}
}
@interface Source : NSObject <ICDeviceBrowserDelegate, ICCameraDeviceDelegate, ICCameraDeviceDownloadDelegate>
@property(nonatomic,strong) ICDeviceBrowser *browser;
@property(nonatomic,strong) ICCameraDevice *camera;
@property(nonatomic,strong) NSArray<ICCameraFile *> *files;
@property(nonatomic,strong) NSString *folder;
@property(nonatomic,strong) NSString *expectedDevice;
@property(nonatomic,strong) NSTimer *watchdog;
@property(nonatomic) NSUInteger limit,index;
@property(nonatomic) BOOL backup,ready;
@end
@implementation Source
- (void)fatal:(NSString *)message {emit(@{@"type":@"fatal",@"message":message?:@"Unknown error"});exit(2);}
- (void)arm:(NSTimeInterval)seconds message:(NSString *)message {
    [self.watchdog invalidate];
    self.watchdog=[NSTimer scheduledTimerWithTimeInterval:seconds repeats:NO block:^(NSTimer *t){[self fatal:message];}];
}
- (void)start {
    self.browser=[ICDeviceBrowser new];self.browser.delegate=self;
    self.browser.browsedDeviceTypeMask=ICDeviceTypeMaskCamera|ICDeviceLocationTypeMaskLocal;
    [self arm:180 message:@"No complete device catalog after 3 minutes. Unlock iPhone, tap Trust, close other photo apps, and retry."];
    [self.browser start];emit(@{@"type":@"status",@"message":@"Looking for connected camera devices…"});
}
- (void)deviceBrowser:(ICDeviceBrowser *)browser didAddDevice:(ICDevice *)device moreComing:(BOOL)moreComing {
    if(![device isKindOfClass:ICCameraDevice.class])return;
    NSString *name=device.name?:@"Unnamed device";
    if(self.expectedDevice&&![name isEqualToString:self.expectedDevice])return;
    if(self.camera){if(self.camera!=device)[self fatal:@"Multiple camera devices found. Disconnect all except your iPhone."];return;}
    self.camera=(ICCameraDevice *)device;self.camera.delegate=self;
    emit(@{@"type":@"status",@"message":[NSString stringWithFormat:@"Found %@; reading catalog…",name]});
    [self.camera requestOpenSession];
}
- (void)deviceBrowser:(ICDeviceBrowser *)browser didRemoveDevice:(ICDevice *)device moreGoing:(BOOL)moreGoing {if(device==self.camera)[self fatal:@"Source disconnected. Completed files are retained."];}
- (void)didRemoveDevice:(ICDevice *)device {if(device==self.camera)[self fatal:@"Source disconnected."];}
- (void)device:(ICDevice *)device didOpenSessionWithError:(NSError *)error {if(error)[self fatal:error.localizedDescription];}
- (void)device:(ICDevice *)device didCloseSessionWithError:(NSError *)error {if(error)[self fatal:error.localizedDescription];}
- (void)deviceDidBecomeReady:(ICDevice *)device {}
- (void)cameraDevice:(ICCameraDevice *)camera didAddItems:(NSArray<ICCameraItem *> *)items {}
- (void)cameraDevice:(ICCameraDevice *)camera didRemoveItems:(NSArray<ICCameraItem *> *)items {}
- (void)cameraDevice:(ICCameraDevice *)camera didRenameItems:(NSArray<ICCameraItem *> *)items {}
- (void)cameraDevice:(ICCameraDevice *)camera didReceiveThumbnail:(CGImageRef)thumbnail forItem:(ICCameraItem *)item error:(NSError *)error {}
- (void)cameraDevice:(ICCameraDevice *)camera didReceiveMetadata:(NSDictionary *)metadata forItem:(ICCameraItem *)item error:(NSError *)error {}
- (void)cameraDeviceDidChangeCapability:(ICCameraDevice *)camera {}
- (void)cameraDeviceDidEnableAccessRestriction:(ICCameraDevice *)device {emit(@{@"type":@"status",@"message":@"Device is locked. Unlock it to continue."});}
- (void)cameraDeviceDidRemoveAccessRestriction:(ICCameraDevice *)device {}
- (void)deviceDidBecomeReadyWithCompleteContentCatalog:(ICCameraDevice *)device {
    if(self.ready)return;self.ready=YES;
    NSMutableArray *files=[NSMutableArray array];unsigned long long bytes=0;
    for(ICCameraItem *item in device.mediaFiles){if([item isKindOfClass:ICCameraFile.class]){ICCameraFile *file=(ICCameraFile *)item;[files addObject:file];if(file.fileSize>0)bytes+=(unsigned long long)file.fileSize;}}
    self.files=files;
    emit(@{@"type":@"catalog",@"device":device.name?:@"Unnamed device",@"count":@(files.count),@"bytes":@(bytes),@"message":[NSString stringWithFormat:@"Catalog ready: %lu exposed files",(unsigned long)files.count]});
    if(!self.backup){exit(0);}
    if(self.limit==0||self.limit>files.count)self.limit=files.count;
    emit(@{@"type":@"plan",@"total":@(self.limit),@"message":[NSString stringWithFormat:@"Attempting %lu files",(unsigned long)self.limit]});
    [self next];
}
- (void)next {
    if(self.index>=self.limit){[self.watchdog invalidate];emit(@{@"type":@"done",@"message":@"Adapter finished"});exit(0);}
    ICCameraFile *file=self.files[self.index];NSString *name=file.name?:@"";
    if(name.length==0||[name containsString:@"/"]||[name containsString:@"\\"]||[name containsString:@":"]||[name isEqualToString:@"."]||[name isEqualToString:@".."]||file.fileSize<=0){
        emit(@{@"type":@"failed",@"index":@(self.index),@"name":name,@"message":@"Unsafe filename or unknown source size"});self.index++;dispatch_async(dispatch_get_main_queue(),^{[self next];});return;
    }
    NSString *dir=[self.folder stringByAppendingPathComponent:[NSString stringWithFormat:@"%08lu",(unsigned long)self.index]];
    NSError *error=nil;
    if(![[NSFileManager defaultManager] createDirectoryAtPath:dir withIntermediateDirectories:NO attributes:nil error:&error]){[self fatal:error.localizedDescription];return;}
    emit(@{@"type":@"status",@"message":[NSString stringWithFormat:@"Downloading %@ (%lu/%lu)",name,(unsigned long)self.index+1,(unsigned long)self.limit]});
    [self arm:1800 message:@"A download exceeded 30 minutes. Partial files retained; reconnect and retry."];
    NSDictionary *options=@{ICDownloadsDirectoryURL:[NSURL fileURLWithPath:dir isDirectory:YES],ICSaveAsFilename:name,ICOverwrite:@NO,ICDeleteAfterSuccessfulDownload:@NO,ICDownloadSidecarFiles:@NO};
    [self.camera requestDownloadFile:file options:options downloadDelegate:self didDownloadSelector:@selector(didDownloadFile:error:options:contextInfo:) contextInfo:NULL];
}
- (void)didDownloadFile:(ICCameraFile *)file error:(NSError *)error options:(NSDictionary *)options contextInfo:(void *)contextInfo {
    NSString *name=file.name?:@"";
    if(error){emit(@{@"type":@"failed",@"index":@(self.index),@"name":name,@"message":error.localizedDescription});}
    else{emit(@{@"type":@"downloaded",@"index":@(self.index),@"name":name,@"bytes":@(file.fileSize)});}
    self.index++;dispatch_async(dispatch_get_main_queue(),^{[self next];});
}
@end
int main(int argc,const char *argv[]){
 @autoreleasepool{
    if(argc<2){return 1;}
    [NSApplication sharedApplication];
    Source *source=[Source new];NSString *mode=[NSString stringWithUTF8String:argv[1]];
    if([mode isEqualToString:@"backup"]&&argc==5){source.backup=YES;source.folder=[NSString stringWithUTF8String:argv[2]];source.expectedDevice=[NSString stringWithUTF8String:argv[3]];source.limit=(NSUInteger)strtoull(argv[4],NULL,10);}
    else if(![mode isEqualToString:@"scan"]){return 1;}
    [source start];[NSApp run];
 }
 return 1;
}