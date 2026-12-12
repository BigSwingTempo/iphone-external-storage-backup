#import <Foundation/Foundation.h>
#import <AppKit/AppKit.h>
#import <ImageCaptureCore/ImageCaptureCore.h>
#import <stdio.h>
#import <stdlib.h>
#import <string.h>

static void emit(NSDictionary *value) {
    NSData *data=[NSJSONSerialization dataWithJSONObject:value options:0 error:nil];
    if(data){fwrite(data.bytes,1,data.length,stdout);fputc('\n',stdout);fflush(stdout);}
}
@interface Source : NSObject <ICDeviceBrowserDelegate, ICCameraDeviceDelegate, ICCameraDeviceDownloadDelegate>
@property(nonatomic,strong) ICDeviceBrowser *browser;
@property(nonatomic,strong) ICCameraDevice *camera;
@property(nonatomic,strong) NSArray<ICCameraFile *> *files;
@property(nonatomic,strong) NSArray<ICCameraFile *> *catalog;
@property(nonatomic) BOOL stopRequested;
@property(nonatomic,strong) NSString *folder;
@property(nonatomic,strong) NSString *expectedDevice;
@property(nonatomic,strong) NSTimer *watchdog;
@property(nonatomic,strong) NSTimer *sessionRetry;
@property(nonatomic) NSUInteger limit,index;
@property(nonatomic) NSUInteger sessionAttempts;
@property(nonatomic) BOOL openingSession;
@property(nonatomic) BOOL backup,ready,persistent,catalogDirty;
@property(nonatomic) NSUInteger catalogItems;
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
    emit(@{@"type":@"status",@"message":[NSString stringWithFormat:@"Found %@; opening photo access…",name]});
    [self openSession];
}
- (void)deviceBrowserDidEnumerateLocalDevices:(ICDeviceBrowser *)browser {
    if(browser.devices.count==0)emit(@{@"type":@"status",@"message":@"Waiting for macOS to make the connected iPhone available…"});
}
- (void)openSession {
    if(!self.camera||self.ready||self.openingSession||self.camera.hasOpenSession)return;
    [self.sessionRetry invalidate];self.sessionRetry=nil;
    if(self.sessionAttempts>=6){[self fatal:@"Apple's photo service still cannot open the iPhone after retrying. Keep it unlocked, reconnect the cable, and retry."];return;}
    self.sessionAttempts++;self.openingSession=YES;
    [self.camera requestOpenSession];
}
- (void)deviceBrowser:(ICDeviceBrowser *)browser didRemoveDevice:(ICDevice *)device moreGoing:(BOOL)moreGoing {if(device==self.camera)[self fatal:@"Source disconnected. Completed files are retained."];}
- (void)didRemoveDevice:(ICDevice *)device {if(device==self.camera)[self fatal:@"Source disconnected."];}
- (void)device:(ICDevice *)device didOpenSessionWithError:(NSError *)error {
    self.openingSession=NO;
    if(!error){[self.sessionRetry invalidate];self.sessionRetry=nil;emit(@{@"type":@"status",@"message":@"Photo session opened; waiting for the complete catalog…"});return;}
    emit(@{@"type":@"status",@"message":[NSString stringWithFormat:@"Photo session: %@ (%@ %ld; restricted=%@, open=%@)",error.localizedDescription,error.domain,(long)error.code,self.camera.isAccessRestrictedAppleDevice?@"yes":@"no",self.camera.hasOpenSession?@"yes":@"no"]});
    BOOL transient=[error.domain isEqualToString:ICErrorDomain]&&(error.code==ICReturnDeviceIsPasscodeLocked||error.code==ICReturnDeviceIsBusyEnumerating);
    if(!transient){[self fatal:error.localizedDescription];return;}
    if(self.sessionAttempts>=6){[self fatal:@"Apple's photo service still reports restricted or busy access. Keep the iPhone unlocked, reconnect it, then retry detection."];return;}
    emit(@{@"type":@"status",@"message":@"Waiting for iPhone photo access; retrying automatically…"});
    self.sessionRetry=[NSTimer scheduledTimerWithTimeInterval:2 repeats:NO block:^(NSTimer *t){[self openSession];}];
}
- (void)device:(ICDevice *)device didCloseSessionWithError:(NSError *)error {[self fatal:error.localizedDescription?:@"Photo connection closed. Detect iPhone again."];}
- (void)deviceDidBecomeReady:(ICDevice *)device {}
- (void)invalidateCatalog {
    if(!self.ready)return;
    if(self.backup){self.catalogDirty=YES;return;}
    [self fatal:@"The phone library changed. Detect iPhone again to refresh the file list."];
}
- (void)cameraDevice:(ICCameraDevice *)camera didAddItems:(NSArray<ICCameraItem *> *)items {
    if(self.ready){[self invalidateCatalog];return;}
    self.catalogItems+=items.count;
    emit(@{@"type":@"status",@"message":[NSString stringWithFormat:@"Reading phone file list: %lu items found…",(unsigned long)self.catalogItems]});
}
- (void)cameraDevice:(ICCameraDevice *)camera didRemoveItems:(NSArray<ICCameraItem *> *)items {[self invalidateCatalog];}
- (void)cameraDevice:(ICCameraDevice *)camera didRenameItems:(NSArray<ICCameraItem *> *)items {[self invalidateCatalog];}
- (void)cameraDevice:(ICCameraDevice *)camera didReceiveThumbnail:(CGImageRef)thumbnail forItem:(ICCameraItem *)item error:(NSError *)error {}
- (void)cameraDevice:(ICCameraDevice *)camera didReceiveMetadata:(NSDictionary *)metadata forItem:(ICCameraItem *)item error:(NSError *)error {}
- (void)cameraDeviceDidChangeCapability:(ICCameraDevice *)camera {}
- (void)cameraDevice:(ICCameraDevice *)camera didReceivePTPEvent:(NSData *)eventData {}
- (void)cameraDeviceDidEnableAccessRestriction:(ICCameraDevice *)device {emit(@{@"type":@"status",@"message":@"iPhone photo access is restricted. Keep it unlocked and complete any Trust prompt; waiting for access…"});}
- (void)cameraDeviceDidRemoveAccessRestriction:(ICCameraDevice *)device {
    emit(@{@"type":@"status",@"message":@"iPhone photo access is available."});
    [self openSession];
}
- (void)deviceDidBecomeReadyWithCompleteContentCatalog:(ICCameraDevice *)device {
    if(self.ready)return;self.ready=YES;[self.watchdog invalidate];[self.sessionRetry invalidate];
    NSMutableArray *files=[NSMutableArray array];unsigned long long bytes=0;
    for(ICCameraItem *item in device.mediaFiles){if([item isKindOfClass:ICCameraFile.class]){ICCameraFile *file=(ICCameraFile *)item;[files addObject:file];if(file.fileSize>0)bytes+=(unsigned long long)file.fileSize;}}
    self.files=files;self.catalog=files;
    NSMutableArray *items=[NSMutableArray array];
    for(NSUInteger i=0;i<files.count;i++){
        ICCameraFile *file=files[i];
        [items addObject:@{@"id":@(i),@"name":file.name?:@"Unnamed file",@"bytes":@(MAX(0,file.fileSize)),@"date":file.creationDate?@([file.creationDate timeIntervalSince1970]*1000):NSNull.null}];
    }
    emit(@{@"items":items,@"type":@"catalog",@"device":device.name?:@"Unnamed device",@"count":@(files.count),@"bytes":@(bytes),@"message":[NSString stringWithFormat:@"Catalog ready: %lu exposed files",(unsigned long)files.count]});
    if(!self.backup){if(self.persistent){emit(@{@"type":@"status",@"message":@"Connected and ready. Keeping the phone connection open for export."});return;}exit(0);}
    if(self.limit==0||self.limit>files.count)self.limit=files.count;
    emit(@{@"type":@"plan",@"total":@(self.limit),@"message":[NSString stringWithFormat:@"Attempting %lu files",(unsigned long)self.limit]});
    [self next];
}
- (void)handleCommand:(NSDictionary *)command {
    if([command[@"command"] isEqual:@"stop"]){if(self.backup)self.stopRequested=YES;return;}
    if(![command[@"command"] isEqual:@"backup"]){[self fatal:@"Unknown phone command"];return;}
    if(!self.ready||self.backup||self.catalogDirty||!self.camera.hasOpenSession){[self fatal:@"Phone connection is no longer ready. Detect iPhone again."];return;}
    if(self.camera.isAccessRestrictedAppleDevice){[self fatal:@"Unlock the iPhone and detect it again before exporting."];return;}
    if(![command[@"device"] isEqual:self.camera.name]){[self fatal:@"Connected phone changed. Detect iPhone again."];return;}
    NSString *folder=command[@"folder"];NSNumber *limit=command[@"limit"];
    if(![folder isKindOfClass:NSString.class]||![folder isAbsolutePath]||![limit isKindOfClass:NSNumber.class]||![@[@0,@10,@50,@100] containsObject:limit]){[self fatal:@"Invalid export command"];return;}
    NSString *order=command[@"order"]?:@"catalog";
    if(![@[@"catalog",@"newest",@"oldest"] containsObject:order]){[self fatal:@"Invalid file order"];return;}
    self.files=self.catalog?:self.files;
    if(![order isEqualToString:@"catalog"]){
        self.files=[self.files sortedArrayWithOptions:NSSortStable usingComparator:^NSComparisonResult(id left,id right){
            ICCameraFile *a=left,*b=right;
            NSDate *ad=a.creationDate,*bd=b.creationDate;
            if(!ad&&!bd)return NSOrderedSame;
            if(!ad)return NSOrderedDescending;
            if(!bd)return NSOrderedAscending;
            return [order isEqualToString:@"newest"]?[bd compare:ad]:[ad compare:bd];
        }];
    }
    if(command[@"ids"]){
        if(![command[@"ids"] isKindOfClass:NSArray.class]){[self fatal:@"Invalid selection IDs"];return;}
        NSMutableArray *chosen=[NSMutableArray array];NSMutableSet *seen=[NSMutableSet set];
        for(id value in command[@"ids"]){
            if(![value isKindOfClass:NSNumber.class]||[value doubleValue]!=[value unsignedIntegerValue]||[value unsignedIntegerValue]>=self.catalog.count||[seen containsObject:value]){[self fatal:@"Invalid or duplicate selection ID"];return;}
            [seen addObject:value];[chosen addObject:self.catalog[[value unsignedIntegerValue]]];
        }
        self.files=chosen;
    }
    self.folder=folder;self.limit=limit.unsignedIntegerValue;self.index=0;self.backup=YES;self.stopRequested=NO;
    if(self.limit==0||self.limit>self.files.count)self.limit=self.files.count;
    emit(@{@"type":@"status",@"message":@"Using the connected phone and existing file list—no repeat scan."});
    emit(@{@"type":@"plan",@"total":@(self.limit),@"message":[NSString stringWithFormat:@"Attempting %lu selected files",(unsigned long)self.limit]});
    [self next];
}
- (void)next {
    if(self.stopRequested||self.index>=self.limit){[self.watchdog invalidate];emit(@{@"type":@"done",@"stopped":@(self.stopRequested&&self.index<self.limit),@"message":self.stopRequested&&self.index<self.limit?@"Stopped after the current download":@"Selected batch finished"});if(self.persistent){self.backup=NO;if(self.catalogDirty)[self fatal:@"The phone library changed. Detect iPhone again before another export."];return;}exit(0);}
    ICCameraFile *file=self.files[self.index];NSString *name=file.name?:@"";
    if(name.length==0||[name containsString:@"/"]||[name containsString:@"\\"]||[name containsString:@":"]||[name isEqualToString:@"."]||[name isEqualToString:@".."]||file.fileSize<=0){
        emit(@{@"type":@"failed",@"index":@(self.index),@"name":name,@"message":@"Unsafe filename or unknown source size"});self.index++;dispatch_async(dispatch_get_main_queue(),^{[self next];});return;
    }
    NSString *dir=[self.folder stringByAppendingPathComponent:[NSString stringWithFormat:@"%08lu",(unsigned long)self.index]];
    NSError *error=nil;
    if(![[NSFileManager defaultManager] createDirectoryAtPath:dir withIntermediateDirectories:NO attributes:nil error:&error]){[self fatal:error.localizedDescription];return;}
    emit(@{@"type":@"status",@"phase":@"downloading",@"name":name,@"message":[NSString stringWithFormat:@"Downloading %@ (%lu/%lu)",name,(unsigned long)self.index+1,(unsigned long)self.limit]});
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
    if(argc==3&&strcmp(argv[1],"storage")==0){
        NSString *path=[NSString stringWithUTF8String:argv[2]];NSError *error=nil;
        NSDictionary *attrs=[[NSFileManager defaultManager] attributesOfFileSystemForPath:path error:&error];
        if(!attrs){emit(@{@"error":error.localizedDescription?:@"Cannot inspect drive"});return 2;}
        emit(@{@"freeBytes":attrs[NSFileSystemFreeSize]?:@0,@"writable":@([[NSFileManager defaultManager] isWritableFileAtPath:path])});return 0;
    }
    [NSApplication sharedApplication];
    Source *source=[Source new];NSString *mode=[NSString stringWithUTF8String:argv[1]];
    if([mode isEqualToString:@"backup"]&&argc==5){source.backup=YES;source.folder=[NSString stringWithUTF8String:argv[2]];source.expectedDevice=[NSString stringWithUTF8String:argv[3]];source.limit=(NSUInteger)strtoull(argv[4],NULL,10);}
    else if([mode isEqualToString:@"serve"]){
      source.persistent=YES;
      dispatch_async(dispatch_get_global_queue(QOS_CLASS_UTILITY,0),^{
        char *line=NULL;size_t capacity=0;
        while(getline(&line,&capacity,stdin)>0){
          NSData *data=[[NSString stringWithUTF8String:line] dataUsingEncoding:NSUTF8StringEncoding];
          id command=data?[NSJSONSerialization JSONObjectWithData:data options:0 error:nil]:nil;
          dispatch_async(dispatch_get_main_queue(),^{
            if([command isKindOfClass:NSDictionary.class])[source handleCommand:command];
            else [source fatal:@"Invalid phone command"];
          });
        }
        free(line);exit(0);
      });
    }
    else if(![mode isEqualToString:@"scan"]){return 1;}
    [source start];[NSApp run];
 }
 return 1;
}
